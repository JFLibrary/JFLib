// conn -- a QUIC connection of a client or a server (RFC 9000, 9001, 9002), without I/O: datagrams
// in, datagrams out, timers, streams for the program, events

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, VecDeque};
use alloc::string::String;
use alloc::vec::Vec;

use super::crypto::{self, HeaderKey, Keys, PacketKey};
use super::frame::{self, Frame};
use super::packet::{self, Kind};
use super::params::{Params, PreferredAddress};
use super::recovery::{self, Congestion, Rtt, Sent, SentPacket, Space, APP, HANDSHAKE, INITIAL};
use super::stream::{self, RecvStream, SendStream};
use super::{Addr, Drbg, Early, Handshake, Level, Ranges, Rd, Secret, CID_LEN, MIN_DATAGRAM};
use super::{
    AEAD_LIMIT_REACHED, APPLICATION_ERROR, CONNECTION_ID_LIMIT_ERROR, CRYPTO_BUFFER_EXCEEDED, CRYPTO_ERROR, FLOW_CONTROL_ERROR, INTERNAL_ERROR, NO_ERROR, PROTOCOL_VIOLATION, STREAM_LIMIT_ERROR,
    STREAM_STATE_ERROR, TRANSPORT_PARAMETER_ERROR,
};

/// the bytes of CRYPTO data a level takes ahead of what the handshake read (RFC 9000 7.5)
const MAX_CRYPTO_AHEAD: u64 = 64 * 1024;
/// the received packet number ranges kept per space
const MAX_RECV_RANGES: usize = 64;
/// the ACK ranges one ACK frame reports
const MAX_ACK_FRAME_RANGES: usize = 32;
/// the connection IDs of the peer kept (active_connection_id_limit we announce)
const MAX_REMOTE_CIDS: u64 = 8;
/// RETIRE_CONNECTION_ID frames waiting to go before the peer is refused
const MAX_RETIRE_PENDING: usize = 32;
/// PATH_RESPONSEs waiting to go (more challenges are not answered)
const MAX_RESPONSES: usize = 8;
/// addresses off the path whose PATH_CHALLENGEs are answered, each with its budget (RFC 9000 8.1)
const MAX_FOREIGN: usize = 4;
/// packets kept until their keys come
const MAX_UNDECRYPTABLE: usize = 16;
/// the peer's retired connection IDs remembered (Conn::retired_seqs)
const MAX_RETIRED_SEQS: usize = 64;
/// the packets a key keeps for the connection's close when no key update could go before its
/// confidentiality limit
const AEAD_CLOSE_ROOM: u64 = 100;
/// the ack-eliciting packets after which an ACK goes at once (RFC 9000 13.2.2)
const ACK_EVERY: u32 = 2;
/// the smallest datagram worth building (less allowance: nothing goes)
const MIN_SEND: usize = 48;
/// the largest datagram tried by path MTU discovery
const PROBE_SIZES: [usize; 2] = [1452, 1350];

/// the settings of a connection
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Config {
    /// milliseconds without packets before the connection goes (0: none of ours)
    pub idle_timeout_ms: u64,
    /// the connection's receive window (MAX_DATA, all streams together)
    pub max_data: u64,
    /// each stream's receive window (MAX_STREAM_DATA): raising max_data alone leaves every
    /// stream at this
    pub stream_window: u64,
    /// the streams the peer may open at once
    pub max_streams_bidi: u64,
    pub max_streams_uni: u64,
    /// the bytes a stream of ours keeps written and not acknowledged
    pub send_buffer: usize,
    /// milliseconds an ACK may wait (max_ack_delay)
    pub max_ack_delay_ms: u64,
    /// the peer must not move to another address
    pub disable_migration: bool,
    /// a client: a NEW_TOKEN token of an earlier connection to this server
    pub token: Vec<u8>,
    /// the key of the stateless reset tokens of our connection IDs (endpoint::reset_token): secret
    /// and random, the same as the endpoint's Policy::reset_key so a server that lost a
    /// connection can still reset it; all zeros (the default): a key of this connection's own
    /// from its seed (unguessable tokens, but no stateless reset after the state is gone)
    pub reset_key: [u8; 32],
    /// a server: what 0-RTT depends on beyond the transport parameters (HTTP/3's settings): a
    /// ticket is taken for 0-RTT only where this is the same as when it was made.  Empty by
    /// default (nothing beyond the transport parameters is compared): a program that changes
    /// settings its 0-RTT depends on puts them here (h3::Config::early_context; netio's
    /// H3Server adds its own)
    pub app_context: Vec<u8>,
    /// a server: the address it asks the client to move to (RFC 9000 9.6).  The program has to take
    /// datagrams there too (netio's server has one socket and refuses it)
    pub preferred_address: Option<(Option<([u8; 4], u16)>, Option<([u8; 16], u16)>)>,
    /// a key update after this many packets of one key (0: only at the limit of the keys)
    pub key_update_packets: u64,
    /// look for a path that takes datagrams larger than 1200 bytes
    pub mtu_discovery: bool,
    /// a reserved transport parameter and reserved version numbers now and then (RFC 9000 18.1)
    pub grease: bool,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            idle_timeout_ms: 30_000,
            max_data: 16 << 20,
            stream_window: 2 << 20,
            max_streams_bidi: 100,
            max_streams_uni: 100,
            send_buffer: 2 << 20,
            max_ack_delay_ms: 25,
            disable_migration: false,
            token: Vec::new(),
            reset_key: [0; 32],
            app_context: Vec::new(),
            preferred_address: None,
            key_update_packets: 0,
            mtu_discovery: true,
            grease: true,
        }
    }
}

/// what happened on a connection, for the program (take_events)
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// the handshake is complete: streams of 1-RTT may go
    Connected,
    /// a client's 0-RTT was taken or refused (data refused is sent again under 1-RTT)
    EarlyData(Early),
    /// the peer opened a stream
    Opened(u64),
    /// a stream has data or its end to read
    Readable(u64),
    /// a stream of ours takes more data
    Writable(u64),
    /// the peer reset its sending half of a stream
    Reset { id: u64, code: u64 },
    /// the peer asked us to stop sending on a stream (we reset it with the same code)
    Stopped { id: u64, code: u64 },
    /// a client: a token for a later connection to this server (NEW_TOKEN)
    NewToken(Vec<u8>),
    /// a connection ID of ours that packets may come to now, and one they no longer come to
    CidNew(Vec<u8>),
    CidRetired(Vec<u8>),
    /// the connection moved to this address of the peer (a server) or of ours (a client's
    /// migration validated)
    Migrated(Addr),
    /// a new path did not validate in time: the connection is back on the one it came from, to
    /// the peer at this address (a client's own move failed: its old socket is the one again)
    PathFailed(Addr),
    /// the connection ended: by the peer or by us (a transport error, the idle timeout, a
    /// stateless reset)
    Closed { app: bool, code: u64, reason: String, by_peer: bool },
}

/// why a stream call failed
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamError {
    /// no such stream (never opened, or done and gone), or not this direction of it
    Unknown,
    /// the peer reset it (its code)
    Reset(u64),
    /// the peer asked us to stop (its code)
    Stopped(u64),
    /// it was ended (FIN or reset) by us
    Finished,
    /// the connection is over
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Handshake,
    Established,
    /// we sent CONNECTION_CLOSE: until then
    Closing(u64),
    /// the peer did: until then
    Draining(u64),
    Closed,
}

/// the keys of a level in both directions
struct Pair {
    rx: Option<Keys>,
    tx: Option<Keys>,
}

/// the 1-RTT keys with their key phases (RFC 9001 6)
struct OneRtt {
    suite: u16,
    rx_hp: HeaderKey,
    tx_hp: HeaderKey,
    rx_secret: Vec<u8>,
    tx_secret: Vec<u8>,
    rx: PacketKey,
    rx_next: PacketKey,
    rx_prev: Option<(PacketKey, u64)>,
    tx: PacketKey,
    rx_phase: bool,
    tx_phase: bool,
    /// the smallest packet number received with `rx`
    rx_first: Option<u64>,
    /// the first packet number sent with `tx`, and whether one of them was acknowledged
    tx_first: Option<u64>,
    tx_acked: bool,
    tx_count: u64,
}

/// a packet sent strictly between the two times was acknowledged (`times`: the send times of
/// packets acknowledged, in any space) -- or perhaps one: a lost packet between them whose late
/// ACK a space could not keep track of (`spans`: each space's times let go)
fn acked_in(times: &Ranges, spans: &[Option<(u64, u64)>; 3], from: u64, to: u64) -> bool {
    let l = &times.list;
    l.get(l.partition_point(|r| r.1 <= from.saturating_add(1))).is_some_and(|&(s, _)| s.max(from + 1) < to) || spans.iter().flatten().any(|&(lo, hi)| hi > from && lo < to)
}

/// a packet kept until its keys come, with what recv knew of its datagram
struct Kept {
    packet: Vec<u8>,
    from: Addr,
    dgram_len: u64,
    dgram_seq: u64,
    /// the datagram counted for its address's budget already
    counted: bool,
    /// and for the path's
    credited: bool,
}

impl Drop for OneRtt {
    fn drop(&mut self) {
        ::crypto::zeroize(&mut self.rx_secret);
        ::crypto::zeroize(&mut self.tx_secret);
    }
}

/// a packet number space: its numbers, what came (for ACKs), its CRYPTO streams, what is in flight
struct PnSpace {
    next_pn: u64,
    recv: Ranges,
    /// packets below are taken as duplicates (ranges no longer kept)
    floor: u64,
    /// packets that need no ACK any more: the ranges ACKs of ours reported that were
    /// acknowledged (a packet below them that comes late is still reported)
    acked: Ranges,
    largest: Option<u64>,
    largest_time: u64,
    unacked: u32,
    ack_now: bool,
    ack_at: Option<u64>,
    crypto_tx: SendStream,
    crypto_rx: RecvStream,
    flight: Space,
    /// PTO probes to send
    probes: u32,
}

impl PnSpace {
    fn new() -> PnSpace {
        PnSpace {
            next_pn: 0,
            recv: Ranges::new(),
            floor: 0,
            acked: Ranges::new(),
            largest: None,
            largest_time: 0,
            unacked: 0,
            ack_now: false,
            ack_at: None,
            crypto_tx: SendStream::new(u64::MAX),
            crypto_rx: RecvStream::new(MAX_CRYPTO_AHEAD),
            flight: Space::default(),
            probes: 0,
        }
    }

    fn duplicate(&self, pn: u64) -> bool {
        pn < self.floor || self.recv.contains(pn)
    }

    /// the ranges an ACK reports, highest first: what came, less what the peer knows we have
    fn ack_ranges(&self) -> Vec<(u64, u64)> {
        let mut left = Ranges { list: self.recv.list.clone() };
        for &(s, e) in &self.acked.list {
            left.remove(s, e);
        }
        // with something to report, the largest that came stays the frame's Largest
        // Acknowledged, acknowledged before or not: ACK Delay is its time (RFC 9000 19.3), and a
        // late lower packet must not seem the largest to the peer's RTT sample
        if !left.list.is_empty() {
            if let Some(l) = self.largest {
                left.insert(l, l + 1);
            }
        }
        let mut v = Vec::new();
        for &(s, e) in left.list.iter().rev() {
            v.push((s, e - 1));
            if v.len() == MAX_ACK_FRAME_RANGES {
                break;
            }
        }
        v
    }

    fn wants_ack(&self, now: u64) -> bool {
        self.unacked > 0 && (self.ack_now || self.ack_at.is_some_and(|t| t <= now))
    }
}

/// a connection ID of ours
struct LocalCid {
    seq: u64,
    cid: Vec<u8>,
    token: [u8; 16],
    announced: bool,
}

/// a connection ID of the peer
struct RemoteCid {
    seq: u64,
    cid: Vec<u8>,
    token: Option<[u8; 16]>,
}

/// a path to the peer
#[derive(Clone)]
struct Path {
    addr: Addr,
    validated: bool,
    /// bytes received and sent on it before it was validated (anti-amplification)
    recv: u64,
    sent: u64,
    /// a PATH_CHALLENGE of ours: until when it waits (and the data last sent), whether to send
    /// it (again)
    challenge: Option<([u8; 8], u64)>,
    challenge_pending: bool,
    /// when it goes again unanswered, a PTO after it went (None: it waits to go): one whose packet was
    /// acknowledged but whose PATH_RESPONSE was lost is no failure (RFC 9000 8.2.4)
    challenge_again: Option<u64>,
    /// the data of each PATH_CHALLENGE sent (each its own), and whether it went in a datagram
    /// of 1200 bytes at least: the answer to one that did proves the smallest MTU as well, one
    /// to a smaller only the address (the latest MAX_TOKENS)
    tokens: Vec<([u8; 8], bool)>,
    /// the data of the challenge in the datagram being built
    token_now: Option<[u8; 8]>,
    mtu: usize,
    /// the next PROBE_SIZES entry its MTU search tries (past the end: none, or done)
    mtu_index: usize,
}

/// the PATH_CHALLENGEs of a path whose data a PATH_RESPONSE may still bring back
const MAX_TOKENS: usize = 8;

/// a client's probe of the server's preferred address (RFC 9000 9.6.1): PATH_CHALLENGEs go
/// there with its connection ID while everything else stays on the path in use; its
/// PATH_RESPONSE moves the connection, `until` without one leaves it where it is
struct Probe {
    addr: Addr,
    cid: Vec<u8>,
    seq: u64,
    data: [u8; 8],
    /// when the next PATH_CHALLENGE goes, and when the probe gives up
    next: u64,
    until: u64,
}

/// a server's PATH_CHALLENGEs on the path the peer left, while the new one is checked (RFC 9000
/// 9.3.3): the move may be a copy of a packet somebody forwarded from elsewhere, and what the
/// peer answers on the path it never left brings the connection back
struct Back {
    /// the data of those sent (the latest MAX_TOKENS); one answered, none goes again
    tokens: Vec<[u8; 8]>,
    /// when the next goes
    next: u64,
}

impl Path {
    fn new(addr: Addr, validated: bool) -> Path {
        Path { addr, validated, recv: 0, sent: 0, challenge: None, challenge_pending: false, challenge_again: None, tokens: Vec::new(), token_now: None, mtu: MIN_DATAGRAM, mtu_index: PROBE_SIZES.len() }
    }

    /// the bytes it may carry now (3 times what came, until validated)
    fn allowance(&self) -> usize {
        if self.validated { usize::MAX } else { (3 * self.recv).saturating_sub(self.sent) as usize }
    }
}

struct Stream {
    send: Option<SendStream>,
    recv: Option<RecvStream>,
    /// the program was told it is readable / writable (until it reads or writes)
    told_readable: bool,
    blocked_write: bool,
}

/// a packet being built
struct Building {
    kind: Kind,
    space: usize,
    pn: u64,
    pn_len: usize,
    payload: Vec<u8>,
    sent: Vec<Sent>,
    ack_eliciting: bool,
}

/// a QUIC connection
pub struct Conn {
    server: bool,
    cfg: Config,
    tls: Box<dyn Handshake>,
    rng: Drbg,
    state: State,
    events: VecDeque<Event>,

    initial: Option<Pair>,
    handshake: Option<Pair>,
    early_tx: Option<Keys>,
    early_rx: Option<Keys>,
    /// a server's 0-RTT read keys go this long after the first 1-RTT packet (three PTOs, RFC
    /// 9001 4.9.3): 0-RTT packets reordered behind it still open, later ones do not
    early_rx_until: Option<u64>,
    one_rtt: Option<OneRtt>,
    /// the 1-RTT read secret before the handshake lets it be used (a client's, ahead of its keys)
    pending_rx: Option<Secret>,
    pending_tx: Option<Secret>,
    spaces: [PnSpace; 3],
    undecryptable: Vec<Kept>,

    /// connection IDs: ours (seq 0 is the one of the handshake), the peer's
    scid: Vec<u8>,
    local_cids: Vec<LocalCid>,
    next_local_seq: u64,
    remote_cids: Vec<RemoteCid>,
    dcid_seq: u64,
    dcid: Vec<u8>,
    /// the peer's connection ID in use before a move (migrate, a client's new address): kept,
    /// not retired, until the new path is decided -- in use again when it fails (no ID sent
    /// from two local addresses, RFC 9000 9.5), retired when it is validated
    kept_dcid: Option<u64>,
    /// a move's new connection ID is in use and its path not decided yet (kept_dcid the one
    /// before; None once the peer retired that)
    moving: bool,
    retire_prior_to: u64,
    /// the peer's connection IDs we retired at or above retire_prior_to (MAX_RETIRED_SEQS of the
    /// latest): a NEW_CONNECTION_ID of one again (late, or sent again) is not taken back
    retired_seqs: VecDeque<u64>,
    /// Retire Prior To took the peer's connection ID in use and left none to take its place (a
    /// frame sent again, of an ID we had retired): none of the old ones may be used any more (RFC
    /// 9000 5.1.2), so nothing goes until a new one comes, no retirement and no close either --
    /// the peer, who asked for this, has to give one
    dcid_gone: bool,
    retire_pending: Vec<u64>,
    /// a client: the Destination Connection ID of its first Initial, and Retry's
    odcid: Vec<u8>,
    retry_scid: Option<Vec<u8>>,
    retry_token: Vec<u8>,
    /// a client: the server's Source Connection ID was taken
    got_server_scid: bool,
    /// a server: the client's first Destination Connection ID (routed until Initial goes)
    initial_dcid: Option<Vec<u8>>,
    /// a server: the client's Source Connection ID of its first Initial (its later Initials and
    /// 0-RTT packets carry the same, RFC 9000 7.2)
    client_scid: Vec<u8>,

    path: Path,
    /// the highest packet of the 1-RTT space with more than probing frames: a move follows those
    /// alone (RFC 9000 9.3), a probe of a higher number says nothing of where the peer is
    largest_non_probing: Option<u64>,
    old_path: Option<Path>,
    /// a server: the path the peer seems to have left (old_path) is asked too
    back: Option<Back>,
    /// the congestion state, RTT estimate and their generation (cc_gen) of the path a move to
    /// another host left: back with that path when the move fails
    old_cc: Option<(Congestion, Rtt, u64)>,
    probe: Option<Probe>,
    /// goes up with every change of the path in use (an MTU probe's ACK counts for its own)
    path_gen: u64,
    /// the congestion state in use (SentPacket::cc_gen), and the last one handed out: a new
    /// state takes the next, never one again (a failed move goes back to its old one)
    cc_gen: u64,
    cc_last: u64,
    /// a client in 0-RTT has the server's transport parameters: its limits wait for 1-RTT
    limits_waiting: bool,
    responses: Vec<(Addr, [u8; 8])>,
    /// a client whose move is not decided: the PATH_CHALLENGEs that came on the socket before it,
    /// answered there (send_old); the next datagram came on it, the one at hand did
    old_answers: Vec<[u8; 8]>,
    next_on_old: bool,
    dgram_on_old: bool,
    /// addresses off the path that sent PATH_CHALLENGEs: the bytes that came from each and the
    /// bytes answered to it (at most 3 times as many: RFC 9000 8.1, an address not validated)
    foreign: Vec<(Addr, u64, u64)>,
    /// this datagram counted already for its address's budget
    dgram_counted: bool,
    /// a client: the server's preferred address it may move to
    preferred: Option<PreferredAddress>,

    rtt: Rtt,
    cc: Congestion,
    pto_count: u32,
    peer_max_ack_delay: u64,
    peer_ack_exp: u64,
    confirmed: bool,
    /// a client: the server has validated our address (an ACK of a Handshake packet, or
    /// HANDSHAKE_DONE)
    address_validated_by_peer: bool,
    handshake_done_pending: bool,

    streams: BTreeMap<u64, Stream>,
    /// our next stream of each kind (index), the peer's limits on them
    next_bidi: u64,
    next_uni: u64,
    peer_max_bidi: u64,
    peer_max_uni: u64,
    /// the peer's streams: opened so far (count) and our limits (MAX_STREAMS)
    opened_bidi: u64,
    opened_uni: u64,
    local_max_bidi: u64,
    local_max_uni: u64,
    max_streams_pending: [bool; 2],
    streams_blocked_pending: [Option<u64>; 2],
    /// the peer's stream windows for ours: bidi (its initial_max_stream_data_bidi_remote), uni
    peer_stream_bidi: u64,
    peer_stream_uni: u64,
    /// its window for the bidi streams it opens (what it receives on them)
    peer_stream_bidi_local: u64,

    tx_max_data: u64,
    tx_data: u64,
    data_blocked_pending: Option<u64>,
    /// the limit a DATA_BLOCKED was sent at (once per limit)
    data_blocked_at: Option<u64>,
    /// the pacer holds packets back until then
    pace_wait: Option<u64>,
    rx_max_data: u64,
    rx_data: u64,
    rx_read: u64,
    max_data_pending: bool,

    peer_params: Option<Params>,
    /// a client's 0-RTT: the server's parameters the session remembered (a server that takes the
    /// 0-RTT may lower none of its limits, RFC 9000 7.4.1)
    early_params: Option<Params>,
    /// the send times of packets acknowledged in any space, down to the earliest that may still
    /// begin or be in a run of losses: persistent congestion needs none acknowledged between
    /// its two losses across all spaces (RFC 9002 7.6.2)
    acked_times: Ranges,
    /// the losses of all spaces, while there is more than one
    cross: recovery::Cross,
    peer_idle_ms: u64,
    peer_cid_limit: u64,
    peer_max_udp: u64,
    peer_no_migration: bool,
    early: Early,
    idle_at: u64,
    /// when that timer last began: a packet came, or the first went after one (whatever the timeout is,
    /// none too)
    active_at: u64,
    /// an ack-eliciting packet went since the last packet came (the idle timer restarts once)
    sent_since_recv: bool,
    /// the length of the datagram recv works on (a server's move to a new path credits it there)
    dgram_len: u64,
    /// which datagram that is (packets kept for their keys remember theirs)
    dgram_seq: u64,
    /// its length is in the path's budget (path.recv) already
    dgram_credited: bool,
    close: Option<(bool, u64, u64, Vec<u8>)>,
    close_due: bool,
    new_tokens: Vec<Vec<u8>>,
    failed_opens: u64,
    mtu_probe: Option<(usize, u32)>,
    key_update_due: bool,
    stats: Stats,
}

/// counts of a connection
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub sent_packets: u64,
    pub recv_packets: u64,
    pub lost_packets: u64,
    pub sent_bytes: u64,
    pub recv_bytes: u64,
    pub key_updates: u64,
    /// a server: the bytes of stream data that came in 0-RTT packets
    pub early_bytes: u64,
}

fn token_of(key: &[u8; 32], cid: &[u8]) -> [u8; 16] {
    super::endpoint::reset_token(key, cid)
}

/// what a connection's server knows of the client's first Initial
#[derive(Clone, Debug)]
pub struct First {
    /// the Destination Connection ID of the client's Initial (the Initial keys come from it)
    pub dcid: Vec<u8>,
    /// the client's Source Connection ID
    pub scid: Vec<u8>,
    /// the client's original Destination Connection ID (dcid, or after a Retry the one of its
    /// first Initial, from the token)
    pub odcid: Vec<u8>,
    /// dcid is the Source Connection ID of our Retry
    pub retried: bool,
    /// a token validated the client's address
    pub validated: bool,
    pub from: Addr,
}

impl Conn {
    fn new(server: bool, mut cfg: Config, tls: Box<dyn Handshake>, seed: [u8; 32], addr: Addr, validated: bool, now: u64) -> Conn {
        // no key given: one from the seed, never the zeros (tokens anyone could compute, RFC
        // 9000 10.3)
        if cfg.reset_key == [0; 32] {
            cfg.reset_key = ::crypto::sha256(&[&seed[..], b" quic stateless reset key"].concat());
        }
        let mut rng = Drbg::new(seed);
        let mut scid = alloc::vec![0u8; CID_LEN];
        rng.fill(&mut scid);
        let token = token_of(&cfg.reset_key, &scid);
        let max_data = cfg.max_data;
        let mb = cfg.max_streams_bidi;
        let mu = cfg.max_streams_uni;
        let idle = cfg.idle_timeout_ms;
        Conn {
            server,
            cfg,
            tls,
            rng,
            state: State::Handshake,
            events: VecDeque::new(),
            initial: None,
            handshake: None,
            early_tx: None,
            early_rx: None,
            early_rx_until: None,
            one_rtt: None,
            pending_rx: None,
            pending_tx: None,
            spaces: [PnSpace::new(), PnSpace::new(), PnSpace::new()],
            undecryptable: Vec::new(),
            scid: scid.clone(),
            local_cids: alloc::vec![LocalCid { seq: 0, cid: scid, token, announced: true }],
            next_local_seq: 1,
            remote_cids: Vec::new(),
            dcid_seq: 0,
            dcid: Vec::new(),
            kept_dcid: None,
            moving: false,
            retire_prior_to: 0,
            retired_seqs: VecDeque::new(),
            dcid_gone: false,
            retire_pending: Vec::new(),
            odcid: Vec::new(),
            retry_scid: None,
            retry_token: Vec::new(),
            got_server_scid: false,
            initial_dcid: None,
            client_scid: Vec::new(),
            path: Path::new(addr, validated),
            largest_non_probing: None,
            old_path: None,
            back: None,
            old_cc: None,
            probe: None,
            path_gen: 0,
            cc_gen: 0,
            cc_last: 0,
            limits_waiting: false,
            responses: Vec::new(),
            old_answers: Vec::new(),
            next_on_old: false,
            dgram_on_old: false,
            foreign: Vec::new(),
            dgram_counted: false,
            preferred: None,
            rtt: Rtt::default(),
            cc: Congestion::new(MIN_DATAGRAM),
            pto_count: 0,
            peer_max_ack_delay: 25_000,
            peer_ack_exp: 3,
            confirmed: false,
            address_validated_by_peer: server,
            handshake_done_pending: false,
            streams: BTreeMap::new(),
            next_bidi: 0,
            next_uni: 0,
            peer_max_bidi: 0,
            peer_max_uni: 0,
            opened_bidi: 0,
            opened_uni: 0,
            local_max_bidi: mb,
            local_max_uni: mu,
            max_streams_pending: [false; 2],
            streams_blocked_pending: [None; 2],
            peer_stream_bidi: 0,
            peer_stream_uni: 0,
            peer_stream_bidi_local: 0,
            tx_max_data: 0,
            tx_data: 0,
            data_blocked_pending: None,
            data_blocked_at: None,
            pace_wait: None,
            rx_max_data: max_data,
            rx_data: 0,
            rx_read: 0,
            max_data_pending: false,
            peer_params: None,
            early_params: None,
            acked_times: Ranges::new(),
            cross: Default::default(),
            peer_idle_ms: 0,
            peer_cid_limit: 2,
            peer_max_udp: 65527,
            peer_no_migration: false,
            early: Early::No,
            active_at: now,
            idle_at: now.saturating_add(if idle > 0 { idle.saturating_mul(1000) } else { 30_000_000 }),
            sent_since_recv: false,
            dgram_len: 0,
            dgram_seq: 0,
            dgram_credited: false,
            close: None,
            close_due: false,
            new_tokens: Vec::new(),
            failed_opens: 0,
            mtu_probe: None,
            key_update_due: false,
            stats: Stats::default(),
        }
    }

    /// our transport parameters
    fn our_params(&self) -> Params {
        let w = self.cfg.stream_window;
        let mut p = Params {
            max_idle_timeout: self.cfg.idle_timeout_ms,
            max_udp_payload_size: 1472,
            initial_max_data: self.cfg.max_data,
            initial_max_stream_data_bidi_local: w,
            initial_max_stream_data_bidi_remote: w,
            initial_max_stream_data_uni: w,
            initial_max_streams_bidi: self.cfg.max_streams_bidi,
            initial_max_streams_uni: self.cfg.max_streams_uni,
            max_ack_delay: self.cfg.max_ack_delay_ms,
            disable_active_migration: self.cfg.disable_migration,
            active_connection_id_limit: MAX_REMOTE_CIDS,
            initial_scid: Some(self.scid.clone()),
            ..Params::default()
        };
        if self.server {
            p.stateless_reset_token = Some(self.local_cids[0].token);
        }
        p
    }

    /// a client connecting to `peer`; `tls` is TLS in QUIC's mode for the server's name, with
    /// the ALPN protocols and the sessions of 0-RTT
    pub fn client(cfg: Config, tls: Box<dyn Handshake>, peer: Addr, seed: [u8; 32], now: u64) -> Conn {
        let mut c = Conn::new(false, cfg, tls, seed, peer, true, now);
        let mut dcid = alloc::vec![0u8; CID_LEN];
        c.rng.fill(&mut dcid);
        c.odcid = dcid.clone();
        c.dcid = dcid.clone();
        c.remote_cids.push(RemoteCid { seq: 0, cid: dcid.clone(), token: None });
        let (ck, sk) = Keys::initial(&dcid);
        c.initial = Some(Pair { rx: Some(sk), tx: Some(ck) });
        c.retry_token = c.cfg.token.clone();
        let grease = c.cfg.grease.then(|| c.rng.u64());
        let params = c.our_params().encode(grease);
        if let Err(e) = c.tls.start(params, [0; 32]) {
            // no ClientHello: closed at once rather than waiting for a timeout
            c.fail(e.code(), e.why, now);
        }
        // 0-RTT: the limits of the session's parameters until the server's come
        if let (Early::Offered, Some(p)) = c.tls.early() {
            if let Ok(p) = Params::decode(&p, true) {
                c.early = Early::Offered;
                c.peer_max_bidi = p.initial_max_streams_bidi;
                c.peer_max_uni = p.initial_max_streams_uni;
                c.tx_max_data = p.initial_max_data;
                c.peer_stream_bidi = p.initial_max_stream_data_bidi_remote;
                c.peer_stream_uni = p.initial_max_stream_data_uni;
                c.peer_stream_bidi_local = p.initial_max_stream_data_bidi_local;
                c.early_params = Some(p);
            }
        }
        let scid = c.scid.clone();
        c.events.push_back(Event::CidNew(scid));
        if let Err(e) = c.handshake_progress(now) {
            c.fail(e.0, e.1, now);
        }
        // a token of an earlier connection (NEW_TOKEN, Config::token) only where the first
        // Initial still takes the ClientHello beside it (half a datagram of it at least): one too
        // large would leave the handshake no room at all, and the server can do without it
        if !c.retry_token.is_empty() {
            let ch = c.spaces[INITIAL].crypto_tx.next(usize::MAX, u64::MAX).map_or(0, |(_, len, _)| len);
            let crypto = ch.min(MIN_DATAGRAM / 2) + 4;
            let need = packet::long_header_len(Kind::Initial, c.dcid.len(), c.scid.len(), c.retry_token.len(), 4, crypto + 16) + 4 + crypto + 16;
            if need > MIN_DATAGRAM {
                c.retry_token.clear();
            }
        }
        c
    }

    /// a server's connection for a client's first Initial (endpoint::unknown says whether to
    /// make one: its Action::Accept carries `first`); the datagram itself goes to recv next
    pub fn server(cfg: Config, tls: Box<dyn Handshake>, first: &First, seed: [u8; 32], now: u64) -> Conn {
        let mut c = Conn::new(true, cfg, tls, seed, first.from, first.validated, now);
        c.dcid = first.scid.clone();
        c.client_scid = first.scid.clone();
        c.remote_cids.push(RemoteCid { seq: 0, cid: first.scid.clone(), token: None });
        let (ck, sk) = Keys::initial(&first.dcid);
        c.initial = Some(Pair { rx: Some(ck), tx: Some(sk) });
        c.initial_dcid = Some(first.dcid.clone());
        let mut p = c.our_params();
        p.original_dcid = Some(first.odcid.clone());
        if first.retried {
            p.retry_scid = Some(first.dcid.clone());
        }
        if let Some((v4, v6)) = c.cfg.preferred_address {
            let mut cid = alloc::vec![0u8; CID_LEN];
            c.rng.fill(&mut cid);
            let token = token_of(&c.cfg.reset_key, &cid);
            c.local_cids.push(LocalCid { seq: 1, cid: cid.clone(), token, announced: true });
            c.next_local_seq = 2;
            c.events.push_back(Event::CidNew(cid.clone()));
            p.preferred_address = Some(PreferredAddress { v4: v4.unwrap_or(([0; 4], 0)), v6: v6.unwrap_or(([0; 16], 0)), cid, token });
        }
        let context = p.early_context(&c.cfg.app_context);
        let grease = c.cfg.grease.then(|| c.rng.u64());
        if let Err(e) = c.tls.start(p.encode(grease), context) {
            c.fail(e.code(), e.why, now);
        }
        let scid = c.scid.clone();
        c.events.push_back(Event::CidNew(scid));
        c.events.push_back(Event::CidNew(first.dcid.clone()));
        c
    }

    // ------------------------------------------------------------------ the program's view

    pub fn is_server(&self) -> bool {
        self.server
    }

    /// the handshake is complete
    pub fn is_established(&self) -> bool {
        self.state == State::Established
    }

    /// closing, draining or closed
    pub fn is_closing(&self) -> bool {
        matches!(self.state, State::Closing(_) | State::Draining(_) | State::Closed)
    }

    /// over: nothing to send or receive any more
    pub fn is_closed(&self) -> bool {
        self.state == State::Closed
    }

    /// the handshake is confirmed (RFC 9001 4.1.2)
    pub fn is_confirmed(&self) -> bool {
        self.confirmed
    }

    /// the peer's current address
    pub fn peer(&self) -> Addr {
        self.path.addr
    }

    /// the peer's address a move in progress goes back to when the new path fails
    pub fn fallback(&self) -> Option<Addr> {
        self.old_path.as_ref().map(|p| p.addr)
    }

    /// the datagram size the path in use takes now (1200 until its MTU search found more)
    pub fn path_mtu(&self) -> usize {
        self.path.mtu
    }

    /// the peer's certificate chain from the handshake (DER, leaf first)
    pub fn peer_certs(&self) -> Vec<Vec<u8>> {
        self.tls.peer_certs()
    }

    /// the application protocol (ALPN)
    pub fn alpn(&self) -> Option<Vec<u8>> {
        self.tls.alpn()
    }

    pub fn resumed(&self) -> bool {
        self.tls.resumed()
    }

    pub fn early(&self) -> Early {
        self.early
    }

    pub fn stats(&self) -> Stats {
        self.stats
    }

    /// the RTT estimate (smoothed, microseconds)
    pub fn rtt_us(&self) -> u64 {
        self.rtt.smoothed
    }

    /// the connection IDs of ours packets may come to now
    pub fn local_cids(&self) -> Vec<Vec<u8>> {
        let mut v: Vec<Vec<u8>> = self.local_cids.iter().map(|c| c.cid.clone()).collect();
        if let Some(d) = &self.initial_dcid {
            v.push(d.clone());
        }
        v
    }

    /// the peer's transport parameters
    pub fn peer_params(&self) -> Option<&Params> {
        self.peer_params.as_ref()
    }

    /// a client: the server's preferred address (RFC 9000 9.6)
    pub fn preferred_address(&self) -> Option<&PreferredAddress> {
        self.preferred.as_ref()
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        self.events.drain(..).collect()
    }

    pub fn has_events(&self) -> bool {
        !self.events.is_empty()
    }

    /// a server: a NEW_TOKEN token for the client (endpoint::Tokens::new_token)
    pub fn send_token(&mut self, token: Vec<u8>) {
        if self.server && !token.is_empty() && self.new_tokens.len() < 4 {
            self.new_tokens.push(token);
        }
    }

    /// a key update of our own (RFC 9001 6.1), as soon as the last one was acknowledged
    pub fn key_update(&mut self) {
        self.key_update_due = true;
    }

    /// ends the connection with the application's error code (a reason for the peer's logs)
    pub fn close(&mut self, code: u64, reason: &[u8], now: u64) {
        if self.is_closing() {
            return;
        }
        self.enter_closing(true, code, 0, reason, now);
        self.events.push_back(Event::Closed { app: true, code, reason: String::from_utf8_lossy(reason).into_owned(), by_peer: false });
    }

    /// a client moves to another local address (its socket changed): the next packets go with a
    /// new connection ID of the peer's and validate the path (RFC 9000 9.2); false: not now (the
    /// handshake is not confirmed, the server forbids it, no spare connection ID, the last move
    /// not decided yet -- its failure goes back to the path that worked, which a second move
    /// would replace with one not known to -- or a probe of the preferred address running: its
    /// answer would move the connection from the old socket's path)
    pub fn migrate(&mut self, now: u64) -> bool {
        if self.server || !self.confirmed || self.peer_no_migration || self.is_closing() || self.path.challenge.is_some() || self.probe.is_some() {
            return false;
        }
        if !self.dcid_for_path() {
            return false;
        }
        let addr = self.path.addr;
        // (from another network, perhaps, though the server's address is the same)
        self.start_path(addr, now, true);
        true
    }

    /// a client moves to the server's preferred address (RFC 9000 9.6.1): the address is probed
    /// first (PATH_CHALLENGE with its connection ID) while all else stays on the path in use;
    /// its PATH_RESPONSE moves the connection there (Event::Migrated), none within three PTOs
    /// (1 s at least) leaves it where it is.  false: none, or not now (the address stays for a
    /// later call: before the handshake is confirmed, while a move of migrate is undecided)
    pub fn migrate_to_preferred(&mut self, to: Addr, now: u64) -> bool {
        if self.server || !self.confirmed || self.is_closing() || self.probe.is_some() || self.path.challenge.is_some() {
            return false;
        }
        let Some(p) = self.preferred.take() else { return false };
        // its ID retired (Retire Prior To past it): the offer is gone
        if self.retire_prior_to > 1 {
            return false;
        }
        // the address's connection ID is sequence number 1 (RFC 9000 5.1.1)
        if !self.remote_cids.iter().any(|c| c.seq == 1) {
            self.remote_cids.push(RemoteCid { seq: 1, cid: p.cid.clone(), token: Some(p.token) });
        }
        let mut data = [0u8; 8];
        self.rng.fill(&mut data);
        let until = now + (3 * self.pto_duration()).max(1_000_000);
        self.probe = Some(Probe { addr: to, cid: p.cid, seq: 1, data, next: now, until });
        true
    }

    /// the probed address answered: the connection moves there with its connection ID (the
    /// one in use retired), its congestion state anew (RFC 9000 9.4)
    fn adopt_probe(&mut self) {
        let Some(p) = self.probe.take() else { return };
        // its connection ID still the peer's to use (not retired meanwhile)
        if !self.remote_cids.iter().any(|c| c.seq == p.seq) {
            return;
        }
        let old = self.dcid_seq;
        if old != p.seq {
            self.retire(old);
        }
        if let Some(k) = self.kept_dcid.take().filter(|k| *k != p.seq && self.remote_cids.iter().any(|c| c.seq == *k)) {
            self.retire(k);
        }
        self.moving = false;
        self.dcid_seq = p.seq;
        self.dcid = p.cid;
        self.path = Path::new(p.addr, true);
        self.path.mtu_index = self.mtu_start();
        self.mtu_probe = None;
        self.path_gen += 1;
        self.old_path = None;
        self.back = None;
        self.old_answers.clear();
        self.old_cc = None;
        self.cc_last += 1;
        self.cc_gen = self.cc_last;
        self.cc.max_datagram = self.path.mtu;
        self.cc.reset();
        self.rtt = Rtt::default();
        self.events.push_back(Event::Migrated(p.addr));
    }

    // ------------------------------------------------------------------ streams

    /// opens a stream of ours -> its ID.  None: the peer's limit is reached (STREAMS_BLOCKED tells it; a
    /// higher one comes without an event of its own: ask again after recv); a client whose handshake is
    /// not done and that sends no 0-RTT (nothing is told then: ask again after Event::Connected); the
    /// connection is closing
    pub fn open(&mut self, bidi: bool) -> Option<u64> {
        if self.is_closing() || (self.one_rtt.is_none() && self.early_tx.is_none() && !self.server) {
            return None;
        }
        let (next, max) = if bidi { (self.next_bidi, self.peer_max_bidi) } else { (self.next_uni, self.peer_max_uni) };
        if next >= max {
            self.streams_blocked_pending[!bidi as usize] = Some(max);
            return None;
        }
        let id = next << 2 | (!bidi as u64) << 1 | self.server as u64;
        if bidi {
            self.next_bidi += 1;
        } else {
            self.next_uni += 1;
        }
        let send_max = if bidi { self.peer_stream_bidi } else { self.peer_stream_uni };
        let recv = bidi.then(|| RecvStream::new(self.cfg.stream_window));
        self.streams.insert(id, Stream { send: Some(SendStream::new(send_max)), recv, told_readable: false, blocked_write: false });
        Some(id)
    }

    /// streams of ours of a kind that may still be opened now
    pub fn can_open(&self, bidi: bool) -> u64 {
        if bidi { self.peer_max_bidi.saturating_sub(self.next_bidi) } else { self.peer_max_uni.saturating_sub(self.next_uni) }
    }

    /// writes to a stream -> the bytes taken (0: its buffer is full; Writable comes when it
    /// takes more)
    pub fn write(&mut self, id: u64, data: &[u8]) -> Result<usize, StreamError> {
        if self.is_closing() {
            return Err(StreamError::Closed);
        }
        let room_total = self.cfg.send_buffer;
        let s = self.streams.get_mut(&id).ok_or(StreamError::Unknown)?;
        let send = s.send.as_mut().ok_or(StreamError::Unknown)?;
        if let Some(c) = send.stopped {
            return Err(StreamError::Stopped(c));
        }
        if send.fin || send.reset.is_some() {
            return Err(StreamError::Finished);
        }
        let room = room_total.saturating_sub(send.buffered());
        // (nothing to write frees no room: a Writable that waits for some stays due)
        if data.is_empty() {
            return Ok(0);
        }
        let n = send.write(data, room);
        s.blocked_write = n < data.len();
        Ok(n)
    }

    /// ends a stream of ours (FIN after its data)
    pub fn finish(&mut self, id: u64) -> Result<(), StreamError> {
        let s = self.streams.get_mut(&id).ok_or(StreamError::Unknown)?;
        let send = s.send.as_mut().ok_or(StreamError::Unknown)?;
        if let Some(c) = send.stopped {
            return Err(StreamError::Stopped(c));
        }
        send.finish();
        Ok(())
    }

    /// resets the sending half of a stream (RESET_STREAM)
    pub fn reset(&mut self, id: u64, code: u64) -> Result<(), StreamError> {
        let s = self.streams.get_mut(&id).ok_or(StreamError::Unknown)?;
        let send = s.send.as_mut().ok_or(StreamError::Unknown)?;
        if !send.done() {
            send.do_reset(code);
        }
        self.gc(id);
        Ok(())
    }

    /// asks the peer to stop sending on a stream (STOP_SENDING); what still comes is dropped
    pub fn stop(&mut self, id: u64, code: u64) -> Result<(), StreamError> {
        let s = self.streams.get_mut(&id).ok_or(StreamError::Unknown)?;
        let recv = s.recv.as_mut().ok_or(StreamError::Unknown)?;
        // not when every byte came (a FIN with pieces missing still wants it) or the peer reset it
        if recv.stop.is_none() && !recv.all_in() {
            recv.stop_at = recv.read;
            recv.stop = Some(code);
            recv.stop_pending = true;
        }
        let consumed = recv.highest - recv.read;
        recv.read = recv.highest;
        recv.discard();
        recv.done_read = true;
        self.rx_read += consumed;
        self.update_max_data();
        self.gc(id);
        Ok(())
    }

    /// reads a stream -> (bytes, the end reached)
    pub fn read(&mut self, id: u64, buf: &mut [u8]) -> Result<(usize, bool), StreamError> {
        let s = self.streams.get_mut(&id).ok_or(StreamError::Unknown)?;
        let recv = s.recv.as_mut().ok_or(StreamError::Unknown)?;
        // (no room: nothing is read, the end neither)
        if buf.is_empty() {
            return Ok((0, false));
        }
        s.told_readable = false;
        if let Some(code) = recv.reset {
            recv.done_read = true;
            self.gc(id);
            return Err(StreamError::Reset(code));
        }
        let (n, fin) = recv.read(buf);
        self.rx_read += n as u64;
        self.update_max_data();
        if fin {
            self.gc(id);
        }
        Ok((n, fin))
    }

    /// something of a stream of the peer's came: data, though what is before it is missing, or its end.
    /// (a stream of a higher number opens the lower ones too, of which nothing may have come yet)
    pub fn stream_begun(&self, id: u64) -> bool {
        self.streams.get(&id).and_then(|s| s.recv.as_ref()).is_none_or(|r| r.highest > 0 || r.final_size.is_some())
    }

    /// the bytes a stream has ready to read
    pub fn readable(&self, id: u64) -> usize {
        self.streams.get(&id).and_then(|s| s.recv.as_ref()).map_or(0, |r| r.ready())
    }

    /// the most a stream's send buffer holds (Config::send_buffer), full or not: what a stream
    /// takes now is writable's
    pub fn send_capacity(&self) -> usize {
        self.cfg.send_buffer
    }

    /// the bytes a stream of ours takes now (its buffer's room; 0 once it ended, was reset or
    /// stopped)
    pub fn writable(&self, id: u64) -> usize {
        self.streams.get(&id).and_then(|s| s.send.as_ref()).map_or(0, |s| if s.fin || s.reset.is_some() || s.stopped.is_some() { 0 } else { self.cfg.send_buffer.saturating_sub(s.buffered()) })
    }

    /// the streams that exist now
    pub fn stream_count(&self) -> usize {
        self.streams.len()
    }

    /// the stream is still the connection's (not yet gone after both its halves were done) --
    /// nothing about what of it was acknowledged
    pub fn has_stream(&self, id: u64) -> bool {
        self.streams.contains_key(&id)
    }

    /// a stream with a sending half of ours that was ever open: one of ours opened (open), or
    /// a bidirectional one the peer opened -- gone since or not; not one never opened, nor a
    /// unidirectional one of the peer's
    pub fn stream_known(&self, id: u64) -> bool {
        let index = id >> 2;
        if stream::by_server(id) == self.server {
            index < if stream::is_uni(id) { self.next_uni } else { self.next_bidi }
        } else {
            !stream::is_uni(id) && index < self.opened_bidi
        }
    }

    /// a stream of ours the connection still has, its sending half reset before all of it was
    /// acknowledged: Reset with the program's code, Stopped with the code of the peer's
    /// STOP_SENDING it answered (None: not reset, or reset after everything was acknowledged,
    /// or gone)
    pub fn stream_aborted(&self, id: u64) -> Option<StreamError> {
        let s = self.streams.get(&id)?.send.as_ref()?;
        let (code, _) = s.reset?;
        if s.delivered_at_reset {
            return None;
        }
        Some(if s.reset_by_stop { StreamError::Stopped(code) } else { StreamError::Reset(code) })
    }

    /// every byte written to a stream of ours so far was acknowledged, the end too when it was written;
    /// a stream gone: true.  After a reset it is true once the RESET_STREAM was acknowledged (at once
    /// when all bytes were before it): the stream is settled then, its bytes need not have arrived --
    /// stream_aborted tells the two apart while the connection still has it
    pub fn stream_sent(&self, id: u64) -> bool {
        // every byte written so far acknowledged, a stream that stays open too (no FIN needed)
        self.streams.get(&id).is_none_or(|s| s.send.as_ref().is_none_or(|s| s.all_acked()))
    }

    fn update_max_data(&mut self) {
        let w = self.cfg.max_data;
        // at half the window left, at least 1 (a window of one byte renews once it is read; a
        // window of 0 never)
        if self.rx_max_data - self.rx_read < (w / 2).max(w.min(1)) {
            self.rx_max_data = self.rx_read + w;
            self.max_data_pending = true;
        }
    }

    /// a stream whose halves are done goes; the peer may open another in its place.  A sending
    /// half is done when all of it, or its RESET_STREAM, was acknowledged (until then a lost
    /// packet's frames go again); a receiving half when the program read its end or the reset,
    /// or stopped it and all of it or the peer's reset came (its final size counted for the
    /// connection's window, a lost STOP_SENDING sent again until then, RFC 9000 13.3: a FIN with
    /// pieces missing before it is not enough)
    fn gc(&mut self, id: u64) {
        let Some(s) = self.streams.get(&id) else { return };
        let send_done = s.send.as_ref().is_none_or(|x| x.done());
        let recv_done = s.recv.as_ref().is_none_or(|r| r.done_read && !r.stop_pending && !r.max_pending && r.all_in());
        if !(send_done && recv_done) {
            return;
        }
        self.streams.remove(&id);
        if stream::by_server(id) != self.server {
            if stream::is_uni(id) {
                self.local_max_uni += 1;
                self.max_streams_pending[1] = true;
            } else {
                self.local_max_bidi += 1;
                self.max_streams_pending[0] = true;
            }
        }
    }

    // ------------------------------------------------------------------ timers

    /// when on_timeout should run next (None: no timer)
    pub fn timeout(&self) -> Option<u64> {
        self.next_timer().filter(|&t| t != u64::MAX)
    }

    fn next_timer(&self) -> Option<u64> {
        match self.state {
            State::Closed => return None,
            State::Closing(t) | State::Draining(t) => return Some(t),
            _ => {}
        }
        let mut t = self.idle_at;
        let mut f = |x: Option<u64>| {
            if let Some(x) = x {
                t = t.min(x);
            }
        };
        f(self.path.challenge.map(|c| c.1.min(self.path.challenge_again.unwrap_or(c.1))));
        // its next PATH_CHALLENGE only with room for it in the congestion window (an ACK makes
        // room, and send looks again then); its end in any case
        let room = self.cc.can_send(MIN_DATAGRAM);
        f(self.probe.as_ref().map(|p| if room { p.next.min(p.until) } else { p.until }));
        f(self.back_due().map(|b| b.0));
        f(self.early_rx_until);
        f(self.one_rtt.as_ref().and_then(|k| k.rx_prev.as_ref().map(|p| p.1)));
        // a server at its anti-amplification limit waits for the client (RFC 9002 6.2.2.1), one
        // without a connection ID of the peer's for a new one
        if self.amp_blocked() || self.dcid_gone {
            return Some(t);
        }
        f(self.loss_timer());
        for (i, s) in self.spaces.iter().enumerate() {
            let keys = match i {
                INITIAL => self.initial.is_some(),
                HANDSHAKE => self.handshake.is_some(),
                _ => self.one_rtt.is_some(),
            };
            if s.unacked > 0 && keys {
                f(s.ack_at);
            }
        }
        f(self.pace_wait);
        Some(t)
    }

    /// (tests, fuzzing) a payload of frames as if a packet of `level` brought it from the peer's
    /// current address
    #[doc(hidden)]
    pub fn test_frames(&mut self, level: Level, payload: &[u8], now: u64) {
        let kind = match level {
            Level::Initial => Kind::Initial,
            Level::Handshake => Kind::Handshake,
            Level::Early => Kind::ZeroRtt,
            Level::App => Kind::Short,
        };
        let from = self.path.addr;
        if let Err(e) = self.frames(kind, level, payload, from, now) {
            self.fail(e.0, e.1, now);
        }
    }

    /// (tests) a space's span of lost send times let go past its limit set, then the space's
    /// flight discarded as when its keys go
    #[doc(hidden)]
    pub fn test_evicted_span(&mut self, space: usize, lo: u64, hi: u64) {
        self.spaces[space].flight.lost_evicted = Some((lo, hi));
        self.discard_flight(space);
    }

    /// (tests) as test_frames with a 1-RTT packet, come on the socket a client used before its move
    #[doc(hidden)]
    pub fn test_frames_on_old(&mut self, payload: &[u8], now: u64) {
        self.dgram_on_old = !self.server && self.old_path.is_some();
        self.test_frames(Level::App, payload, now);
        self.dgram_on_old = false;
    }

    /// (tests) the PATH_RESPONSEs waiting to go on the path in use
    #[doc(hidden)]
    pub fn test_responses(&self) -> usize {
        self.responses.iter().filter(|r| r.0 == self.path.addr).count()
    }

    /// (tests) the record of a packet sent let go, as an ACK-only one's past MAX_IN_FLIGHT_PACKETS
    #[doc(hidden)]
    pub fn test_forget_sent(&mut self, space: usize, pn: u64) {
        if let Some(p) = self.spaces[space].flight.sent.remove(&pn) {
            if p.ack_eliciting {
                self.spaces[space].flight.ack_eliciting_in_flight -= 1;
            }
            self.uncount(&p);
        }
    }

    /// (tests) packets lost in a space, as an ACK or the timer finds them -> persistent congestion
    #[doc(hidden)]
    pub fn test_persistent(&mut self, space: usize, lost: &[(u64, SentPacket)]) -> Option<(u64, u64)> {
        let r = self.persistent_over(space, lost);
        self.prune_acked_times(lost.iter().map(|l| l.1.time).min());
        r
    }

    /// (tests) a connection ID of the peer's as its frame gave it, with the reset token
    #[doc(hidden)]
    pub fn test_remote_cid(&self, seq: u64) -> Option<(Vec<u8>, [u8; 16])> {
        self.remote_cids.iter().find(|c| c.seq == seq).and_then(|c| c.token.map(|t| (c.cid.clone(), t)))
    }

    /// (tests) a connection ID of the peer's retired by this side (as after a failed move)
    #[doc(hidden)]
    pub fn test_retire(&mut self, seq: u64) {
        self.retire(seq);
    }

    /// (tests) the next packet number of a space (0 Initial, 1 Handshake, 2 1-RTT)
    #[doc(hidden)]
    pub fn test_next_pn(&self, space: usize) -> u64 {
        self.spaces[space].next_pn
    }

    /// (tests) the 1-RTT key's use: its packets sealed so far and whether one of them was
    /// acknowledged (a key update may go only then) -> the key's confidentiality limit
    #[doc(hidden)]
    pub fn test_key_use(&mut self, count: u64, acked: bool) -> u64 {
        match self.one_rtt.as_mut() {
            Some(k) => {
                k.tx_count = count;
                k.tx_acked = acked;
                crypto::confidentiality_limit(k.suite)
            }
            None => 0,
        }
    }

    /// (tests) as test_frames, as if they came in a datagram of `dgram_len` bytes from `from`
    #[doc(hidden)]
    pub fn test_frames_from(&mut self, level: Level, payload: &[u8], from: Addr, dgram_len: u64, now: u64) {
        let kind = match level {
            Level::Initial => Kind::Initial,
            Level::Handshake => Kind::Handshake,
            Level::Early => Kind::ZeroRtt,
            Level::App => Kind::Short,
        };
        self.dgram_len = dgram_len;
        self.dgram_seq += 1;
        self.dgram_counted = false;
        if let Err(e) = self.frames(kind, level, payload, from, now) {
            self.fail(e.0, e.1, now);
        }
    }

    /// (tests) the data of the path's PATH_CHALLENGEs sent, each with whether it went in 1200
    /// bytes
    #[doc(hidden)]
    pub fn test_challenges(&self) -> Vec<([u8; 8], bool)> {
        self.path.tokens.clone()
    }

    /// (tests) the path's PATH_CHALLENGE goes again, as when a packet with it was lost
    #[doc(hidden)]
    pub fn test_rechallenge(&mut self) {
        if self.path.challenge.is_some() {
            self.path.challenge_pending = true;
        }
    }

    /// (tests) the pacer holds every packet back until `until`
    #[doc(hidden)]
    pub fn test_hold_pacer(&mut self, until: u64) {
        self.cc.test_hold(until);
    }

    /// (tests) the timers and what waits, as text
    #[doc(hidden)]
    pub fn debug_state(&self) -> String {
        alloc::format!(
            "dcid_seq {} remote_seqs {:?} state {:?} idle {} loss {:?} acks {:?} pace {:?} challenge {:?} amp {} allowance {} inflight {:?} cc {} / {} probes {:?} pto_count {} crypto_pending {:?} keys i{} h{} 1rtt {} acked_times {} cc_gen {} rtt {}",
            self.dcid_seq,
            self.remote_cids.iter().map(|c| c.seq).collect::<Vec<_>>(),
            self.state,
            self.idle_at,
            self.loss_timer(),
            self.spaces.iter().map(|s| (s.unacked, s.ack_at, s.ack_now)).collect::<Vec<_>>(),
            self.pace_wait,
            self.path.challenge.map(|c| c.1),
            self.amp_blocked(),
            self.path.allowance().min(1 << 30),
            self.spaces.iter().map(|s| s.flight.ack_eliciting_in_flight).collect::<Vec<_>>(),
            self.cc.in_flight,
            self.cc.window,
            self.spaces.iter().map(|s| s.probes).collect::<Vec<_>>(),
            self.pto_count,
            self.spaces.iter().map(|s| s.crypto_tx.next(10_000, u64::MAX)).collect::<Vec<_>>(),
            self.initial.is_some(),
            self.handshake.is_some(),
            self.one_rtt.is_some(),
            self.acked_times.len(),
            self.cc_gen,
            self.rtt.smoothed
        )
    }

    /// nothing may go on the path until more comes from it
    fn amp_blocked(&self) -> bool {
        self.server && !self.path.validated && self.path.allowance() < MIN_SEND
    }

    fn pto_duration(&self) -> u64 {
        self.rtt.pto_base() << self.pto_count.min(16)
    }

    /// the loss detection timer (RFC 9002 A.8)
    fn loss_timer(&self) -> Option<u64> {
        let mut earliest: Option<u64> = None;
        for s in &self.spaces {
            if let Some(l) = s.flight.loss_time {
                earliest = Some(earliest.map_or(l, |e| e.min(l)));
            }
        }
        if earliest.is_some() {
            return earliest;
        }
        // a server at its anti-amplification limit sets no PTO, nor does who has no connection ID
        // to send with
        if self.amp_blocked() || self.dcid_gone {
            return None;
        }
        let dur = self.pto_duration();
        let mut best: Option<u64> = None;
        for (i, s) in self.spaces.iter().enumerate() {
            if s.flight.ack_eliciting_in_flight == 0 {
                continue;
            }
            let mut d = dur;
            if i == APP {
                if !self.confirmed {
                    continue;
                }
                d += self.peer_max_ack_delay << self.pto_count.min(16);
            }
            let t = s.flight.last_ack_eliciting.unwrap_or(0) + d;
            best = Some(best.map_or(t, |b| b.min(t)));
        }
        // a client whose address the server has not validated keeps probing (RFC 9002 6.2.2.1) with
        // nothing in flight that a PTO is set for: nothing at all, or 0-RTT packets alone
        if best.is_none() && !self.address_validated_by_peer {
            best = Some(self.spaces[INITIAL].flight.last_ack_eliciting.unwrap_or(0).max(self.active_at) + dur);
        }
        best
    }

    fn pto_space(&self) -> usize {
        let mut best = (u64::MAX, INITIAL);
        for (i, s) in self.spaces.iter().enumerate() {
            if s.flight.ack_eliciting_in_flight == 0 || (i == APP && !self.confirmed) {
                continue;
            }
            let t = s.flight.last_ack_eliciting.unwrap_or(0);
            if t < best.0 {
                best = (t, i);
            }
        }
        if best.0 == u64::MAX {
            if self.handshake.as_ref().is_some_and(|h| h.tx.is_some()) { HANDSHAKE } else if self.initial.is_some() { INITIAL } else { APP }
        } else {
            best.1
        }
    }

    /// the idle timeout (RFC 9000 10.1): the smaller of both sides' max_idle_timeout, the one
    /// that is not 0; both 0: none (u64::MAX) once the peer's parameters are known -- until then
    /// 30 s, so a handshake with nobody ends
    fn idle_us(&self) -> u64 {
        let ours = self.cfg.idle_timeout_ms;
        let peer = self.peer_idle_ms;
        let ms = match (ours, peer) {
            (0, 0) if self.peer_params.is_some() => return u64::MAX,
            (0, 0) => 30_000,
            (0, p) => p,
            (o, 0) => o,
            (o, p) => o.min(p),
        };
        // a varint of milliseconds may not fit in microseconds: saturated
        ms.saturating_mul(1000).max(3 * self.pto_duration())
    }

    /// when the connection goes idle from `now` (u64::MAX: never)
    fn idle_from(&self, now: u64) -> u64 {
        now.saturating_add(self.idle_us())
    }

    fn restart_idle(&mut self, now: u64) {
        self.active_at = now;
        self.idle_at = self.idle_from(now);
    }

    pub fn on_timeout(&mut self, now: u64) {
        match self.state {
            State::Closed => return,
            State::Closing(t) | State::Draining(t) => {
                if now >= t {
                    self.state = State::Closed;
                }
                return;
            }
            _ => {}
        }
        if now >= self.idle_at {
            self.state = State::Closed;
            self.events.push_back(Event::Closed { app: false, code: NO_ERROR, reason: String::from("idle timeout"), by_peer: false });
            return;
        }
        if self.probe.as_ref().is_some_and(|p| now >= p.until) {
            // the preferred address did not answer: the connection stays where it is
            self.probe = None;
        }
        // a server's 0-RTT read keys go at their time, not only when a 0-RTT packet comes
        if self.early_rx_until.is_some_and(|t| now >= t) {
            self.early_rx = None;
            self.early_rx_until = None;
        }
        if self.path.challenge.is_some_and(|c| now >= c.1) {
            self.path_failed(now);
        } else if self.path.challenge.is_some() && self.path.challenge_again.is_some_and(|t| now >= t) {
            self.path.challenge_again = None;
            self.path.challenge_pending = true;
        }
        if let Some(k) = self.one_rtt.as_mut() {
            if k.rx_prev.as_ref().is_some_and(|p| now >= p.1) {
                k.rx_prev = None;
            }
        }
        if self.pace_wait.is_some_and(|t| now >= t) {
            self.pace_wait = None;
        }
        for s in self.spaces.iter_mut() {
            if s.unacked > 0 && s.ack_at.is_some_and(|t| now >= t) {
                s.ack_now = true;
            }
        }
        if self.loss_timer().is_some_and(|t| now >= t) {
            self.on_loss_timer(now);
        }
    }

    fn on_loss_timer(&mut self, now: u64) {
        // a loss by time threshold
        for i in 0..3 {
            if self.spaces[i].flight.loss_time.is_some_and(|t| now >= t) {
                let lost = self.spaces[i].flight.detect_lost(now, &self.rtt);
                // a loss by the timer counts for persistent congestion as one by an ACK (of this
                // path's congestion state)
                let here: Vec<(u64, SentPacket)> = lost.iter().filter(|(_, p)| p.cc_gen == self.cc_gen).cloned().collect();
                let pc = self.persistent_over(i, &here).is_some();
                self.prune_acked_times(None);
                self.on_lost(i, lost, now);
                if pc {
                    self.cc.on_persistent();
                }
                return;
            }
        }
        // the PTO: one or two probes of the space
        let space = self.pto_space();
        self.pto_count += 1;
        let s = &mut self.spaces[space];
        s.probes = 2;
        // what the packets in flight carried goes again in the probes (they may still be
        // acknowledged; a piece acknowledged is not sent again)
        let frames: Vec<Sent> = s.flight.sent.values().filter(|p| p.ack_eliciting).flat_map(|p| p.frames.clone()).collect();
        for f in frames {
            self.requeue(space, &f);
        }
    }

    // ------------------------------------------------------------------ receiving

    /// a client that still reads the socket it used before its move (migrate): the datagram recv
    /// takes next came there.  Its PATH_CHALLENGEs are answered on that path (RFC 9000 8.2.2):
    /// send_old has the datagrams to send by that socket, until the move is decided
    pub fn next_on_old_socket(&mut self) {
        self.next_on_old = true;
    }

    /// a datagram from `from`
    pub fn recv(&mut self, datagram: &mut [u8], from: Addr, now: u64) {
        // (the move decided meanwhile: there is one path again)
        self.dgram_on_old = core::mem::take(&mut self.next_on_old) && !self.server && self.old_path.is_some();
        if matches!(self.state, State::Draining(_) | State::Closed) {
            return;
        }
        self.stats.recv_bytes += datagram.len() as u64;
        self.dgram_len = datagram.len() as u64;
        self.dgram_seq += 1;
        self.dgram_counted = false;
        // bytes from the current path count for its anti-amplification limit (RFC 8.1)
        self.dgram_credited = false;
        if from == self.path.addr {
            self.credit_path();
        }
        if let State::Closing(_) = self.state {
            // a CONNECTION_CLOSE again for packets that keep coming (RFC 9000 10.2.1)
            self.close_due = true;
            return;
        }
        let mut off = 0;
        let mut any = false;
        while off < datagram.len() {
            let rest = &mut datagram[off..];
            let Some(h) = packet::parse(rest, CID_LEN) else { break };
            let end = h.end;
            let kind = h.kind;
            match kind {
                Kind::VersionNegotiation => {
                    self.on_version_negotiation(rest);
                    return;
                }
                Kind::Retry => {
                    self.on_retry(rest);
                    return;
                }
                Kind::Unsupported => return,
                _ => {}
            }
            let r = self.recv_packet(&mut datagram[off..off + end], from, now);
            match r {
                Ok(true) => any = true,
                Ok(false) => {}
                Err(e) => {
                    self.fail(e.0, e.1, now);
                    return;
                }
            }
            if self.is_closing() {
                return;
            }
            off += end;
        }
        if !any {
            self.check_reset(datagram, now);
        }
    }

    /// the last 16 bytes of a datagram that opened no packet are a stateless reset token of
    /// the peer's (RFC 9000 10.3.1)
    fn check_reset(&mut self, d: &[u8], now: u64) {
        if d.len() < packet::MIN_RESET || d[0] & 0x80 != 0 {
            return;
        }
        let tail = &d[d.len() - 16..];
        let hit = self.remote_cids.iter().any(|c| c.token.is_some_and(|t| ::crypto::ct_eq(&t, tail)));
        if hit {
            self.state = State::Draining(now + 3 * self.pto_duration());
            self.events.push_back(Event::Closed { app: false, code: NO_ERROR, reason: String::from("stateless reset"), by_peer: true });
        }
    }

    fn on_version_negotiation(&mut self, p: &[u8]) {
        // a client before any packet of the server: no version in common ends it, one that
        // lists ours is ignored (RFC 9000 6.2)
        if self.server || self.got_server_scid || self.retry_scid.is_some() {
            return;
        }
        let Some(h) = packet::parse(p, CID_LEN) else { return };
        if h.dcid != self.scid.as_slice() || h.scid != self.odcid.as_slice() {
            return;
        }
        let Some(list) = packet::versions(h.token) else { return };
        if list.contains(&super::VERSION) {
            return;
        }
        self.state = State::Closed;
        self.events.push_back(Event::Closed { app: false, code: NO_ERROR, reason: String::from("no QUIC version in common (Version Negotiation)"), by_peer: true });
    }

    fn on_retry(&mut self, p: &[u8]) {
        // a client takes one Retry, before any Initial of the server (RFC 9000 17.2.5.2)
        if self.server || self.got_server_scid || self.retry_scid.is_some() {
            return;
        }
        let Some(h) = packet::parse(p, CID_LEN) else { return };
        if h.dcid != self.scid.as_slice() || h.scid == self.dcid.as_slice() || h.token.is_empty() || !packet::retry_valid(p, &self.odcid) {
            return;
        }
        let new_dcid = Vec::from(h.scid);
        self.retry_token = Vec::from(h.token);
        self.retry_scid = Some(new_dcid.clone());
        self.dcid = new_dcid.clone();
        self.remote_cids = alloc::vec![RemoteCid { seq: 0, cid: new_dcid.clone(), token: None }];
        let (ck, sk) = Keys::initial(&new_dcid);
        self.initial = Some(Pair { rx: Some(sk), tx: Some(ck) });
        // the Initial's CRYPTO data and every 0-RTT packet go again; no RTT sample of them
        for space in [INITIAL, APP] {
            let lost: Vec<SentPacket> = self.spaces[space].flight.discard();
            for p in lost {
                for f in &p.frames {
                    self.requeue(space, f);
                }
            }
            self.spaces[space].probes = 0;
        }
        // congestion control and loss recovery begin anew with their timers (RFC 9002 6.3); the
        // packet numbers go on
        self.cc.reset();
        self.rtt = Rtt::default();
        self.pto_count = 0;
        self.pace_wait = None;
    }

    /// one packet of a datagram -> Ok(true): it opened and was processed; Ok(false): dropped
    fn recv_packet(&mut self, p: &mut [u8], from: Addr, now: u64) -> Result<bool, (u64, &'static str)> {
        let Some(h) = packet::parse(p, CID_LEN) else { return Ok(false) };
        let kind = h.kind;
        let dcid = Vec::from(h.dcid);
        let scid = Vec::from(h.scid);
        let pn_offset = h.pn_offset;
        let end = h.end;
        let token_len = h.token.len();
        // the packet must be for one of our connection IDs
        let ours = self.local_cids.iter().any(|c| c.cid == dcid) || self.initial_dcid.as_deref() == Some(dcid.as_slice());
        if !ours {
            return Ok(false);
        }
        let space = match kind {
            Kind::Initial => INITIAL,
            Kind::Handshake => HANDSHAKE,
            _ => APP,
        };
        // a client's Initial in a datagram under 1200 bytes: dropped (RFC 9000 14.1), on a route
        // the server knows too
        if kind == Kind::Initial && self.server && self.dgram_len < MIN_DATAGRAM as u64 {
            return Ok(false);
        }
        // a server's Initial carries no token (RFC 9000 17.2.2): dropped, never a connection
        // error -- nothing has authenticated it yet, and one injected must not end the connection
        if kind == Kind::Initial && !self.server && token_len != 0 {
            return Ok(false);
        }
        if kind == Kind::ZeroRtt && !self.server {
            return Ok(false);
        }
        // a client takes the server's Source Connection ID from its first Initial; long headers
        // after it must carry the same
        if self.server {
            // a long header's Source Connection ID: the client's first one for Initial and 0-RTT
            // packets, the one in use for the others
            let want = if kind == Kind::ZeroRtt || kind == Kind::Initial { &self.client_scid } else { &self.dcid };
            if kind != Kind::Short && scid != *want {
                return Ok(false);
            }
        } else if kind != Kind::Short {
            if !self.got_server_scid {
                if kind != Kind::Initial {
                    // a Handshake packet before the server's Initial: kept for later
                    self.keep_undecryptable(p, from);
                    return Ok(false);
                }
            } else if scid != self.dcid && self.dcid_seq == 0 && !self.confirmed {
                return Ok(false);
            }
        }
        // the header protection key of the packet's level
        let hp = match kind {
            Kind::Initial => self.initial.as_ref().and_then(|k| k.rx.as_ref()).map(|k| k.header.clone()),
            Kind::Handshake => self.handshake.as_ref().and_then(|k| k.rx.as_ref()).map(|k| k.header.clone()),
            Kind::ZeroRtt => self.early_rx.as_ref().filter(|_| self.early_rx_until.is_none_or(|t| now < t)).map(|k| k.header.clone()),
            _ => self.one_rtt.as_ref().map(|k| k.rx_hp.clone()),
        };
        let Some(hp) = hp else {
            // keys not yet here (reordering): kept a little while; keys gone: dropped
            let later = match kind {
                Kind::Handshake => self.handshake.is_none() && self.spaces[HANDSHAKE].recv.is_empty() && !self.confirmed,
                Kind::Short => self.one_rtt.is_none(),
                Kind::ZeroRtt => false,
                _ => false,
            };
            if later {
                self.keep_undecryptable(p, from);
            }
            return Ok(false);
        };
        let mut work = Vec::from(&p[..end]);
        let Some((pn_len, truncated)) = packet::unprotect(&mut work, pn_offset, end, &hp) else { return Ok(false) };
        let pn = packet::decode_pn(self.spaces[space].largest, truncated, pn_len);
        // past the packet number space (2^62 - 1 the largest): dropped before it is opened
        if pn > (1u64 << 62) - 1 {
            return Ok(false);
        }
        let hdr_end = pn_offset + pn_len;
        if end < hdr_end + 16 {
            return Ok(false);
        }
        let first = work[0];
        let (aad, rest) = work.split_at_mut(hdr_end);
        let (body, tag) = rest.split_at_mut(end - hdr_end - 16);
        let tag: [u8; 16] = match (&*tag).try_into() {
            Ok(t) => t,
            Err(_) => return Ok(false),
        };
        let opened = match kind {
            Kind::Initial => self.initial.as_ref().and_then(|k| k.rx.as_ref()).is_some_and(|k| k.packet.open(pn, aad, body, &tag)),
            Kind::Handshake => self.handshake.as_ref().and_then(|k| k.rx.as_ref()).is_some_and(|k| k.packet.open(pn, aad, body, &tag)),
            Kind::ZeroRtt => {
                if self.early_rx_until.is_some_and(|t| now >= t) {
                    self.early_rx = None;
                }
                self.early_rx.as_ref().is_some_and(|k| k.packet.open(pn, aad, body, &tag))
            }
            _ => self.open_one_rtt(first & 0x04 != 0, pn, aad, body, &tag, now)?,
        };
        if opened && kind == Kind::Short && self.early_rx.is_some() && self.early_rx_until.is_none() {
            self.early_rx_until = Some(now + 3 * self.pto_duration());
        }
        if !opened {
            self.failed_opens += 1;
            let limit = self.one_rtt.as_ref().map_or(1 << 52, |k| crypto::integrity_limit(k.suite));
            if self.failed_opens >= limit {
                return Err((AEAD_LIMIT_REACHED, "too many packets that do not open"));
            }
            return Ok(false);
        }
        // the reserved bits are zero once the protection is off (RFC 9000 17.2, 17.3.1)
        let reserved = if kind == Kind::Short { first & 0x18 } else { first & 0x0c };
        if reserved != 0 {
            return Err((PROTOCOL_VIOLATION, "reserved header bits set"));
        }
        // a client that moves to another host although it was asked not to (disable_active_
        // migration; the server's preferred address aside): its packets there are dropped, no
        // stateless reset (RFC 9000 9) -- a port changed by a NAT is no move of its own, that
        // path is validated (on_new_address)
        if self.server && kind == Kind::Short && from != self.path.addr && self.cfg.disable_migration && self.cfg.preferred_address.is_none() && !from.same_host(&self.path.addr) {
            return Ok(false);
        }
        if self.spaces[space].duplicate(pn) {
            return Ok(true);
        }
        self.stats.recv_packets += 1;
        if !self.server && kind == Kind::Initial && !self.got_server_scid {
            self.got_server_scid = true;
            self.dcid = scid.clone();
            if let Some(c) = self.remote_cids.iter_mut().find(|c| c.seq == 0) {
                c.cid = scid.clone();
            }
        }
        // a server's client proved its address: a Handshake packet (RFC 9000 8.1) from it -- one from
        // another address says nothing of the path in use (its limit of 3 times what came stays).  A
        // 1-RTT packet from the first path does too, should all Handshake packets have come from
        // elsewhere (it names a connection ID of ours, 8.1 again; a path moved to is validated by
        // PATH_CHALLENGE alone).  Initial keys go with any Handshake packet (RFC 9001 4.9.1)
        if self.server && from == self.path.addr && (kind == Kind::Handshake || (kind == Kind::Short && self.path_gen == 0)) {
            self.path.validated = true;
        }
        if self.server && kind == Kind::Handshake {
            self.drop_space(INITIAL);
        }
        let payload = Vec::from(&*body);
        let level = match kind {
            Kind::Initial => Level::Initial,
            Kind::Handshake => Level::Handshake,
            Kind::ZeroRtt => Level::Early,
            _ => Level::App,
        };
        let info = self.frames(kind, level, &payload, from, now)?;
        // a packet of 1-RTT from another address: the peer moved (or probes it)
        if kind == Kind::Short && from != self.path.addr {
            let largest = self.largest_non_probing.is_none_or(|l| pn > l);
            self.on_new_address(from, info.probing_only, largest, now)?;
        }
        if space == APP && !info.probing_only {
            self.largest_non_probing = self.largest_non_probing.max(Some(pn));
        }
        // the packet's frames may have dropped its space (the handshake confirmed): no ACK then
        let gone = match space {
            INITIAL => self.initial.is_none(),
            HANDSHAKE => self.handshake.is_none(),
            _ => false,
        };
        if gone {
            self.restart_idle(now);
            self.sent_since_recv = false;
            return Ok(true);
        }
        let s = &mut self.spaces[space];
        if s.largest.is_some_and(|l| pn < l) || s.largest.is_some_and(|l| pn > l + 1) {
            s.ack_now = true; // out of order: an ACK at once (RFC 9000 13.2.1)
        }
        if s.largest.is_none_or(|l| pn > l) {
            s.largest = Some(pn);
            s.largest_time = now;
        }
        s.recv.insert(pn, pn + 1);
        if s.recv.len() > MAX_RECV_RANGES {
            s.recv.cap(MAX_RECV_RANGES);
            s.floor = s.recv.min().unwrap_or(0);
            let floor = s.floor;
            s.acked.remove(0, floor);
        }
        if info.ack_eliciting {
            s.unacked += 1;
            if space != APP || s.unacked >= ACK_EVERY {
                s.ack_now = true;
            }
            if s.ack_at.is_none() {
                s.ack_at = Some(now + if space == APP { self.cfg.max_ack_delay_ms * 1000 } else { 0 });
            }
        }
        self.restart_idle(now);
        self.sent_since_recv = false;
        Ok(true)
    }

    fn keep_undecryptable(&mut self, p: &[u8], from: Addr) {
        if self.undecryptable.len() < MAX_UNDECRYPTABLE {
            self.undecryptable.push(Kept { packet: Vec::from(p), from, dgram_len: self.dgram_len, dgram_seq: self.dgram_seq, counted: self.dgram_counted, credited: self.dgram_credited });
        }
    }

    /// the datagram recv works on counted for its address's budget: its packets kept for their
    /// keys say so too (their datagram counts once)
    fn mark_counted(&mut self) {
        self.dgram_counted = true;
        let seq = self.dgram_seq;
        for k in self.undecryptable.iter_mut().filter(|k| k.dgram_seq == seq) {
            k.counted = true;
        }
    }

    /// the datagram recv works on came on the path in use: its length is in the path's budget
    /// now, once (its packets kept for their keys say so too)
    fn credit_path(&mut self) {
        if self.dgram_credited {
            return;
        }
        self.path.recv += self.dgram_len;
        self.dgram_credited = true;
        let seq = self.dgram_seq;
        for k in self.undecryptable.iter_mut().filter(|k| k.dgram_seq == seq) {
            k.credited = true;
        }
    }

    /// packets kept for keys that came now, each in its own datagram's context (its length for
    /// a move's budget, counted once), the datagram at hand's restored after
    fn retry_undecryptable(&mut self, now: u64) -> Result<(), (u64, &'static str)> {
        if self.undecryptable.is_empty() {
            return Ok(());
        }
        let list = core::mem::take(&mut self.undecryptable);
        let at_hand = (self.dgram_len, self.dgram_seq, self.dgram_counted, self.dgram_credited);
        let mut r = Ok(());
        let mut last = None;
        for mut k in list {
            if last != Some(k.dgram_seq) {
                self.dgram_len = k.dgram_len;
                self.dgram_seq = k.dgram_seq;
                self.dgram_counted = k.counted;
                self.dgram_credited = k.credited;
                last = Some(k.dgram_seq);
            }
            // one from an address the connection moved to since (the packet before it, of
            // another datagram, did): its bytes came on that path, and count there when it opens
            match self.recv_packet(&mut k.packet, k.from, now) {
                Ok(true) if k.from == self.path.addr => self.credit_path(),
                Ok(_) => {}
                Err(e) => {
                    r = Err(e);
                    break;
                }
            }
        }
        (self.dgram_len, self.dgram_seq, self.dgram_counted, self.dgram_credited) = at_hand;
        r
    }

    /// opens a 1-RTT packet with the keys of its key phase, rolling the keys over when the
    /// peer updated them (RFC 9001 6.3)
    fn open_one_rtt(&mut self, phase: bool, pn: u64, aad: &[u8], body: &mut [u8], tag: &[u8; 16], now: u64) -> Result<bool, (u64, &'static str)> {
        let pto3 = 3 * self.pto_duration();
        let Some(k) = self.one_rtt.as_mut() else { return Ok(false) };
        if phase == k.rx_phase {
            let ok = k.rx.open(pn, aad, body, tag);
            if ok && k.rx_first.is_none_or(|f| pn < f) {
                k.rx_first = Some(pn);
            }
            return Ok(ok);
        }
        // an older packet of the previous phase
        if k.rx_first.is_some_and(|f| pn < f) {
            return Ok(k.rx_prev.as_ref().is_some_and(|p| p.0.open(pn, aad, body, tag)));
        }
        if !k.rx_next.open(pn, aad, body, tag) {
            return Ok(false);
        }
        // the peer updated its keys: ours follow (RFC 9001 6.2)
        let next_secret = crypto::next_secret(k.suite, &k.rx_secret);
        let next_next = crypto::next_secret(k.suite, &next_secret);
        let nn = PacketKey::new(k.suite, &next_next).ok_or((INTERNAL_ERROR, "keys"))?;
        let mut old_secret = core::mem::replace(&mut k.rx_secret, next_secret);
        ::crypto::zeroize(&mut old_secret);
        let mut nnsec = next_next;
        ::crypto::zeroize(&mut nnsec);
        let cur = core::mem::replace(&mut k.rx, core::mem::replace(&mut k.rx_next, nn));
        k.rx_prev = Some((cur, now + pto3));
        k.rx_phase = phase;
        k.rx_first = Some(pn);
        if k.tx_phase != phase {
            let s = crypto::next_secret(k.suite, &k.tx_secret);
            k.tx = PacketKey::new(k.suite, &s).ok_or((INTERNAL_ERROR, "keys"))?;
            let mut old = core::mem::replace(&mut k.tx_secret, s);
            ::crypto::zeroize(&mut old);
            k.tx_phase = phase;
            k.tx_first = None;
            k.tx_acked = false;
            k.tx_count = 0;
            self.stats.key_updates += 1;
        }
        Ok(true)
    }

    /// our own key update, when the last one was acknowledged
    fn maybe_key_update(&mut self) {
        let due = self.key_update_due || self.one_rtt.as_ref().is_some_and(|k| (self.cfg.key_update_packets > 0 && k.tx_count >= self.cfg.key_update_packets) || k.tx_count >= crypto::confidentiality_limit(k.suite).saturating_sub(1000));
        if !due || !self.confirmed {
            return;
        }
        let Some(k) = self.one_rtt.as_mut() else { return };
        if !k.tx_acked || k.tx_phase != k.rx_phase {
            return;
        }
        let s = crypto::next_secret(k.suite, &k.tx_secret);
        let Some(key) = PacketKey::new(k.suite, &s) else { return };
        k.tx = key;
        let mut old = core::mem::replace(&mut k.tx_secret, s);
        ::crypto::zeroize(&mut old);
        k.tx_phase = !k.tx_phase;
        k.tx_first = None;
        k.tx_acked = false;
        k.tx_count = 0;
        self.key_update_due = false;
        self.stats.key_updates += 1;
    }

    /// the frames of a packet
    fn frames(&mut self, kind: Kind, level: Level, payload: &[u8], from: Addr, now: u64) -> Result<FrameInfo, (u64, &'static str)> {
        let mut r = Rd::new(payload);
        let mut info = FrameInfo { ack_eliciting: false, probing_only: true };
        if payload.is_empty() {
            return Err((PROTOCOL_VIOLATION, "a packet without frames"));
        }
        while !r.is_empty() {
            let f = frame::parse(&mut r).map_err(|e| (e.code, "a frame that cannot be read"))?;
            if !frame::allowed(kind, &f) {
                return Err((PROTOCOL_VIOLATION, "a frame its packet type must not carry"));
            }
            if f.ack_eliciting() {
                info.ack_eliciting = true;
            }
            if !f.probing() {
                info.probing_only = false;
            }
            self.frame(level, f, from, now)?;
            if self.is_closing() {
                break;
            }
        }
        Ok(info)
    }

    fn frame(&mut self, level: Level, f: Frame, from: Addr, now: u64) -> Result<(), (u64, &'static str)> {
        let space = match level {
            Level::Initial => INITIAL,
            Level::Handshake => HANDSHAKE,
            _ => APP,
        };
        match f {
            Frame::Padding(_) | Frame::Ping => {}
            Frame::Ack { ranges, delay, .. } => self.on_ack(space, &ranges, delay, now)?,
            Frame::Crypto { offset, data } => {
                let s = &mut self.spaces[space];
                let room_end = s.crypto_rx.read + MAX_CRYPTO_AHEAD;
                if offset + data.len() as u64 > room_end {
                    return Err((CRYPTO_BUFFER_EXCEEDED, "CRYPTO data too far ahead"));
                }
                s.crypto_rx.max = room_end;
                s.crypto_rx.on_data(offset, data, false).map_err(|c| (c, "CRYPTO data"))?;
                let ready = s.crypto_rx.take_ready();
                if !ready.is_empty() {
                    self.tls.read(level, &ready).map_err(|e| (e.code(), e.why))?;
                    self.handshake_progress(now)?;
                }
            }
            Frame::NewToken(t) => {
                if self.server {
                    return Err((PROTOCOL_VIOLATION, "NEW_TOKEN from a client"));
                }
                self.events.push_back(Event::NewToken(Vec::from(t)));
            }
            Frame::Stream { id, offset, data, fin } => {
                self.peer_stream(id, true)?;
                let Some(s) = self.streams.get_mut(&id) else { return Ok(()) };
                let recv = s.recv.as_mut().ok_or((STREAM_STATE_ERROR, "STREAM on a stream of ours that only sends"))?;
                let grew = recv.on_data(offset, data, fin).map_err(|c| (c, "STREAM data"))?;
                if level == Level::Early {
                    self.stats.early_bytes += data.len() as u64;
                }
                self.rx_data += grew;
                if self.rx_data > self.rx_max_data {
                    return Err((FLOW_CONTROL_ERROR, "more data than MAX_DATA allows"));
                }
                // data dropped after STOP_SENDING counts as read; its end lets the stream go
                if recv.stop.is_some() {
                    self.rx_read += grew;
                    recv.read = recv.highest;
                    let ended = recv.final_size.is_some();
                    self.update_max_data();
                    if ended {
                        self.gc(id);
                    }
                } else if recv.readable() && !s.told_readable {
                    s.told_readable = true;
                    self.events.push_back(Event::Readable(id));
                }
            }
            Frame::ResetStream { id, code, final_size } => {
                self.peer_stream(id, true)?;
                let Some(s) = self.streams.get_mut(&id) else { return Ok(()) };
                let recv = s.recv.as_mut().ok_or((STREAM_STATE_ERROR, "RESET_STREAM on a stream of ours that only sends"))?;
                let had = recv.reset.is_some();
                let unread = recv.highest - recv.read;
                let grew = recv.on_reset(code, final_size).map_err(|c| (c, "RESET_STREAM"))?;
                self.rx_data += grew;
                if self.rx_data > self.rx_max_data {
                    return Err((FLOW_CONTROL_ERROR, "more data than MAX_DATA allows"));
                }
                if !had {
                    // what will never be read frees the connection's window
                    self.rx_read += unread + grew;
                    recv.read = recv.highest;
                    let stopped = recv.stop.is_some();
                    if stopped {
                        recv.done_read = true;
                    }
                    self.update_max_data();
                    if stopped {
                        self.gc(id);
                    } else {
                        self.events.push_back(Event::Reset { id, code });
                    }
                }
            }
            Frame::StopSending { id, code } => {
                self.peer_stream(id, false)?;
                let Some(s) = self.streams.get_mut(&id) else { return Ok(()) };
                let send = s.send.as_mut().ok_or((STREAM_STATE_ERROR, "STOP_SENDING on a stream that only receives"))?;
                if send.stopped.is_none() {
                    send.stopped = Some(code);
                    if !send.done() && send.reset.is_none() {
                        send.do_reset(code);
                        send.reset_by_stop = true;
                    }
                    self.events.push_back(Event::Stopped { id, code });
                }
            }
            Frame::MaxData(m) => self.tx_max_data = self.tx_max_data.max(m),
            Frame::MaxStreamData { id, max } => {
                self.peer_stream(id, false)?;
                if let Some(s) = self.streams.get_mut(&id) {
                    let send = s.send.as_mut().ok_or((STREAM_STATE_ERROR, "MAX_STREAM_DATA on a stream that only receives"))?;
                    send.max = send.max.max(max);
                }
            }
            Frame::MaxStreams { bidi, max } => {
                if bidi {
                    self.peer_max_bidi = self.peer_max_bidi.max(max);
                } else {
                    self.peer_max_uni = self.peer_max_uni.max(max);
                }
            }
            Frame::DataBlocked(_) => {}
            Frame::StreamDataBlocked { id, .. } => self.peer_stream(id, true)?,
            Frame::StreamsBlocked { .. } => {}
            Frame::NewConnectionId { seq, retire_prior_to, cid, token } => self.on_new_cid(seq, retire_prior_to, cid, token)?,
            Frame::RetireConnectionId(seq) => self.on_retire_cid(seq)?,
            // on the path a client is leaving: answered there
            Frame::PathChallenge(d) if self.dgram_on_old && from == self.path.addr => {
                if self.old_answers.len() < MAX_RESPONSES {
                    self.old_answers.push(d);
                }
            }
            Frame::PathChallenge(d) => {
                // from off the path: the datagram counts once for that address's budget
                if from != self.path.addr && !self.dgram_counted {
                    self.mark_counted();
                    let n = self.dgram_len;
                    match self.foreign.iter_mut().find(|f| f.0 == from) {
                        Some(f) => f.1 = f.1.saturating_add(n),
                        None => {
                            if self.foreign.len() >= MAX_FOREIGN {
                                self.foreign.remove(0);
                            }
                            self.foreign.push((from, n, 0));
                        }
                    }
                }
                if self.responses.len() < MAX_RESPONSES {
                    self.responses.push((from, d));
                }
            }
            Frame::PathResponse(d) => {
                // a PATH_RESPONSE validates the path its PATH_CHALLENGE went on, whichever way
                // it came (RFC 9000 8.2.2)
                if self.probe.as_ref().is_some_and(|p| p.data == d) {
                    self.adopt_probe();
                } else if self.back.as_ref().is_some_and(|b| b.tokens.contains(&d)) {
                    // the path the peer left is there still: whether the peer is on it says the
                    // packet's other frames (on_new_address)
                    self.back = None;
                } else if let Some(full) = self.path.challenge.and(self.path.tokens.iter().find(|t| t.0 == d)).map(|t| t.1) {
                    // the address is validated; the path is, with the smallest MTU, only by
                    // the answer to a challenge that went in 1200 bytes -- one that went smaller
                    // (the budget of an address not validated) is followed by one that does, and
                    // the old path stays until it is answered (RFC 9000 8.2.1, 9.3)
                    self.path.validated = true;
                    if full {
                        self.path.challenge = None;
                        self.path.challenge_pending = false;
                        self.path.tokens.clear();
                        self.old_path = None;
                        self.back = None;
                        self.old_answers.clear();
                        self.path_decided(true);
                        self.old_cc = None;
                        self.events.push_back(Event::Migrated(self.path.addr));
                    } else {
                        let mut data = [0u8; 8];
                        self.rng.fill(&mut data);
                        let wait = (3 * self.pto_duration()).max(1_000_000);
                        self.path.challenge = Some((data, now + wait));
                        self.path.challenge_pending = true;
                    }
                }
            }
            Frame::Close { app, code, reason, .. } => {
                self.state = State::Draining(now + 3 * self.pto_duration());
                self.events.push_back(Event::Closed { app, code, reason: String::from_utf8_lossy(reason).into_owned(), by_peer: true });
            }
            Frame::HandshakeDone => {
                if self.server {
                    return Err((PROTOCOL_VIOLATION, "HANDSHAKE_DONE from a client"));
                }
                self.on_confirmed();
            }
        }
        Ok(())
    }

    /// a stream the peer refers to: its own opens it (and those below it); ours must exist
    /// (`receiving`: a frame about what the peer sends)
    fn peer_stream(&mut self, id: u64, receiving: bool) -> Result<(), (u64, &'static str)> {
        let ours = stream::by_server(id) == self.server;
        let uni = stream::is_uni(id);
        if ours {
            let next = if uni { self.next_uni } else { self.next_bidi };
            if id >> 2 >= next {
                return Err((STREAM_STATE_ERROR, "a frame for a stream of ours not yet opened"));
            }
            if uni && receiving {
                return Err((STREAM_STATE_ERROR, "data on a stream of ours that only sends"));
            }
            return Ok(());
        }
        if uni && !receiving {
            return Err((STREAM_STATE_ERROR, "a frame about sending on a stream that only receives"));
        }
        let index = id >> 2;
        let (opened, max) = if uni { (self.opened_uni, self.local_max_uni) } else { (self.opened_bidi, self.local_max_bidi) };
        if index >= max {
            return Err((STREAM_LIMIT_ERROR, "a stream past MAX_STREAMS"));
        }
        if index < opened {
            return Ok(()); // open, or done and gone
        }
        for i in opened..=index {
            let sid = i << 2 | (uni as u64) << 1 | (!self.server) as u64;
            let send = (!uni).then(|| SendStream::new(self.peer_stream_bidi_local));
            self.streams.insert(sid, Stream { send, recv: Some(RecvStream::new(self.cfg.stream_window)), told_readable: false, blocked_write: false });
            self.events.push_back(Event::Opened(sid));
        }
        if uni {
            self.opened_uni = index + 1;
        } else {
            self.opened_bidi = index + 1;
        }
        Ok(())
    }

    fn on_new_cid(&mut self, seq: u64, retire_prior_to: u64, cid: &[u8], token: [u8; 16]) -> Result<(), (u64, &'static str)> {
        if self.dcid.is_empty() {
            return Err((PROTOCOL_VIOLATION, "NEW_CONNECTION_ID to a peer of zero-length connection IDs"));
        }
        // an ID known already (a frame sent again) is not taken twice, but a Retire Prior To
        // that went up still counts (RFC 9000 19.15)
        let known = match self.remote_cids.iter().find(|c| c.seq == seq) {
            Some(c) if c.cid != cid || c.token.is_some_and(|t| t != token) => {
                return Err((PROTOCOL_VIOLATION, "NEW_CONNECTION_ID: a sequence number again with another ID"));
            }
            Some(_) => true,
            None => false,
        };
        // one we retired already (late, or sent again): not taken back, it stays retired (the
        // frame's Retire Prior To still counts)
        let retired = !known && self.retired_seqs.contains(&seq);
        if !known && !retired {
            if self.remote_cids.iter().any(|c| c.cid == cid) {
                return Err((PROTOCOL_VIOLATION, "NEW_CONNECTION_ID: an ID again with another sequence number"));
            }
            if seq < self.retire_prior_to {
                // already retired
                self.queue_retire(seq)?;
            } else {
                self.remote_cids.push(RemoteCid { seq, cid: Vec::from(cid), token: Some(token) });
            }
        }
        if retire_prior_to > self.retire_prior_to {
            self.retire_prior_to = retire_prior_to;
            // below it every one is retired anyway
            self.retired_seqs.retain(|s| *s >= retire_prior_to);
            // the preferred address's ID (sequence number 1) goes too: an offer not taken up
            // yet ends with it, the ID retired though never used
            if retire_prior_to > 1 && self.preferred.take().is_some() && !self.remote_cids.iter().any(|c| c.seq == 1) {
                self.queue_retire(1)?;
            }
            let gone: Vec<u64> = self.remote_cids.iter().filter(|c| c.seq < retire_prior_to).map(|c| c.seq).collect();
            // a probe whose connection ID goes ends with it (the peer drops packets with it)
            if self.probe.as_ref().is_some_and(|p| p.seq < retire_prior_to) {
                self.probe = None;
            }
            for s in gone {
                self.remote_cids.retain(|c| c.seq != s);
                self.queue_retire(s)?;
                if self.kept_dcid == Some(s) {
                    self.kept_dcid = None;
                }
            }
            if self.dcid_seq < retire_prior_to {
                // the path in use takes another ID than a probe's (the probe's moves to the new
                // path when it answers); with none but that one, the probe ends
                let probe_seq = self.probe.as_ref().map(|p| p.seq);
                let mut next = self.remote_cids.iter().map(|c| c.seq).filter(|s| Some(*s) != probe_seq && Some(*s) != self.kept_dcid).min();
                if next.is_none() && probe_seq.is_some() {
                    self.probe = None;
                    next = probe_seq;
                }
                // none but the preferred address's, good for any path (RFC 9000 9.6.3): the offer
                // ends with it, no probe goes under an ID in use elsewhere
                if next.is_none() {
                    if let Some(p) = self.preferred.take() {
                        self.remote_cids.push(RemoteCid { seq: 1, cid: p.cid, token: Some(p.token) });
                        next = Some(1);
                    }
                }
                // none but the one kept for a move's failure: in use rather than a retired one
                if next.is_none() {
                    next = self.kept_dcid.take();
                }
                match next {
                    Some(n) => {
                        let c = self.remote_cids.iter().find(|c| c.seq == n).map(|c| c.cid.clone()).unwrap_or_default();
                        self.dcid_seq = n;
                        self.dcid = c;
                    }
                    None => self.dcid_gone = true,
                }
            }
        }
        // a new one after the one in use went: it is in use now, the others are retired under it
        if self.dcid_gone {
            if let Some((seq, cid)) = self.remote_cids.iter().min_by_key(|c| c.seq).map(|c| (c.seq, c.cid.clone())) {
                self.dcid_seq = seq;
                self.dcid = cid;
                self.dcid_gone = false;
            }
        }
        // the preferred address's ID counts as one of them from its transport parameters on
        // (kept apart until the move takes it into remote_cids)
        let held = self.remote_cids.len() as u64 + (self.preferred.is_some() && !self.remote_cids.iter().any(|c| c.seq == 1)) as u64;
        if held > MAX_REMOTE_CIDS {
            return Err((CONNECTION_ID_LIMIT_ERROR, "more connection IDs than active_connection_id_limit"));
        }
        Ok(())
    }

    fn queue_retire(&mut self, seq: u64) -> Result<(), (u64, &'static str)> {
        // the preferred address's ID retired: the address is not to be moved to with it
        if seq == 1 {
            self.preferred = None;
        }
        if !self.retire_pending.contains(&seq) {
            self.retire_pending.push(seq);
        }
        if self.retire_pending.len() > MAX_RETIRE_PENDING {
            return Err((CONNECTION_ID_LIMIT_ERROR, "too many connection IDs to retire"));
        }
        Ok(())
    }

    /// retires a connection ID of the peer's (ours to stop using)
    fn retire(&mut self, seq: u64) {
        self.remote_cids.retain(|c| c.seq != seq);
        if seq >= self.retire_prior_to && !self.retired_seqs.contains(&seq) {
            if self.retired_seqs.len() >= MAX_RETIRED_SEQS {
                self.retired_seqs.pop_front();
            }
            self.retired_seqs.push_back(seq);
        }
        let _ = self.queue_retire(seq);
    }

    /// moves to an unused connection ID of the peer's (retiring the one in use)
    fn next_dcid(&mut self) -> bool {
        let cur = self.dcid_seq;
        let Some(n) = self.unused_dcid() else { return false };
        self.retire(cur);
        self.use_dcid(n);
        true
    }

    /// an unused connection ID of the peer's: not the one in use, not a probe's (its
    /// PATH_RESPONSE moves the connection to it), not the one kept for a move's failure
    fn unused_dcid(&self) -> Option<u64> {
        let cur = self.dcid_seq;
        let probe_seq = self.probe.as_ref().map(|p| p.seq);
        self.remote_cids.iter().map(|c| c.seq).filter(|s| *s != cur && Some(*s) != probe_seq && Some(*s) != self.kept_dcid).min()
    }

    fn use_dcid(&mut self, seq: u64) {
        let cid = self.remote_cids.iter().find(|c| c.seq == seq).map(|c| c.cid.clone()).unwrap_or_default();
        self.dcid_seq = seq;
        self.dcid = cid;
    }

    /// a new connection ID of the peer's for a path that is validated now: the one in use is
    /// kept for the path's failure (one of a path in between, never decided, is retired)
    fn dcid_for_path(&mut self) -> bool {
        let cur = self.dcid_seq;
        let Some(n) = self.unused_dcid() else { return false };
        if !self.moving {
            self.kept_dcid = Some(cur);
            self.moving = true;
        } else {
            self.retire(cur);
        }
        self.use_dcid(n);
        true
    }

    /// the new path is decided: validated (the kept ID goes) or failed (the kept one is in use
    /// again and the failed path's goes; the kept one retired by the peer meanwhile: another
    /// unused one, the failed path's retired all the same)
    fn path_decided(&mut self, validated: bool) {
        if !core::mem::take(&mut self.moving) {
            return;
        }
        let kept = self.kept_dcid.take().filter(|k| self.remote_cids.iter().any(|c| c.seq == *k));
        match (validated, kept) {
            (true, Some(k)) if k != self.dcid_seq => self.retire(k),
            (true, _) => {}
            (false, Some(k)) => {
                let failed = self.dcid_seq;
                self.use_dcid(k);
                if failed != k {
                    self.retire(failed);
                }
            }
            (false, None) => {
                let _ = self.next_dcid();
            }
        }
    }

    fn on_retire_cid(&mut self, seq: u64) -> Result<(), (u64, &'static str)> {
        if seq >= self.next_local_seq {
            return Err((PROTOCOL_VIOLATION, "RETIRE_CONNECTION_ID of a sequence number never sent"));
        }
        if let Some(i) = self.local_cids.iter().position(|c| c.seq == seq) {
            if self.local_cids.len() == 1 {
                return Err((PROTOCOL_VIOLATION, "RETIRE_CONNECTION_ID of our last connection ID"));
            }
            let c = self.local_cids.remove(i);
            if c.cid == self.scid {
                self.scid = self.local_cids[0].cid.clone();
            }
            self.events.push_back(Event::CidRetired(c.cid));
            self.issue_cids();
        }
        Ok(())
    }

    /// as many connection IDs of ours as the peer takes (at most 4 at once)
    fn issue_cids(&mut self) {
        if !self.confirmed && !self.server {
            return;
        }
        if self.one_rtt.is_none() {
            return;
        }
        let want = self.peer_cid_limit.min(4) as usize;
        while self.local_cids.len() < want {
            let mut cid = alloc::vec![0u8; CID_LEN];
            self.rng.fill(&mut cid);
            let token = token_of(&self.cfg.reset_key, &cid);
            let seq = self.next_local_seq;
            self.next_local_seq += 1;
            self.local_cids.push(LocalCid { seq, cid: cid.clone(), token, announced: false });
            self.events.push_back(Event::CidNew(cid));
        }
    }

    /// a 1-RTT packet from another address
    fn on_new_address(&mut self, from: Addr, probing_only: bool, largest: bool, now: u64) -> Result<(), (u64, &'static str)> {
        if probing_only || !largest {
            return Ok(()); // answered (PATH_RESPONSE), the connection stays where it is
        }
        if !self.server {
            return Ok(()); // a client does not follow a server to another address
        }
        // asked not to move: only a NAT's new port of the same host comes here (other hosts'
        // packets were dropped), and that path is validated as any other
        if !self.confirmed {
            return Ok(());
        }
        // on the path it had left, the new one's check not done: it never moved, a copy of one
        // of its packets came first from elsewhere.  That path was validated: it is in use again
        // with its state, as when the new one fails (RFC 9000 9.3, 9.3.2)
        if self.old_path.as_ref().is_some_and(|p| p.addr == from) {
            self.path_failed(now);
            return Ok(());
        }
        // the peer moved: a new connection ID of its own for the new path when one is spare
        // (RFC 9000 9.5), the path validated, congestion state anew unless only the port changed
        let _ = self.dcid_for_path();
        self.start_path(from, now, false);
        self.back = self.old_path.is_some().then(|| Back { tokens: Vec::new(), next: now });
        // the datagram that brought the move came from the new address: it counts there, so the
        // server may answer at once (its PATH_CHALLENGE, a PATH_RESPONSE, data) within three
        // times it (RFC 9000 9.3, 8.1) -- counted on another path before, it was not on this one
        self.dgram_credited = false;
        self.credit_path();
        Ok(())
    }

    /// moves to a path and validates it (PATH_CHALLENGE); the old one comes back when it fails.  Its MTU
    /// and congestion state begin anew (RFC 9000 9.4, 14.2.1) unless the peer's port is all that changed:
    /// a client that moves itself (`own`) has another local address, whose network may be another
    fn start_path(&mut self, addr: Addr, now: u64, own: bool) {
        let same_path = addr.same_host(&self.path.addr) && !own;
        let old = core::mem::replace(&mut self.path, Path::new(addr, false));
        self.path_gen += 1;
        // the path to fall back to: one whose check is done (its address and its 1200 bytes); a
        // path whose address alone was validated, its check still running, leaves the one kept
        let checked = old.validated && old.challenge.is_none();
        if checked {
            self.old_path = Some(old.clone());
        }
        // a new port of the same host: its MTU and search go on; else both anew (RFC 8899 / 9000 14.2.1)
        if same_path {
            self.path.mtu = old.mtu;
            self.path.mtu_index = old.mtu_index;
        } else {
            self.path.mtu = MIN_DATAGRAM;
            self.path.mtu_index = if self.confirmed { self.mtu_start() } else { PROBE_SIZES.len() };
        }
        self.mtu_probe = None;
        if !same_path {
            // the path that worked keeps its estimates for a failure (one in between, never
            // decided, has none worth keeping) -- also when the path left is such a one that
            // shared the kept path's state (a new port of the same host): that state is the
            // kept path's still
            let shared = self.old_path.is_some() && self.old_cc.is_none();
            if checked || shared {
                self.old_cc = Some((self.cc.clone(), self.rtt, self.cc_gen));
            }
            self.cc_last += 1;
            self.cc_gen = self.cc_last;
            // the new path's datagram size first: the initial window comes from it
            self.cc.max_datagram = self.path.mtu;
            self.cc.reset();
            self.rtt = Rtt::default();
        }
        let mut d = [0u8; 8];
        self.rng.fill(&mut d);
        let wait = (3 * self.pto_duration()).max(1_000_000);
        self.path.challenge = Some((d, now + wait));
        self.path.challenge_pending = true;
        // a client's own move is valid as soon as the server answers; until then it may send
        if !self.server {
            self.path.validated = true;
        }
    }

    /// the new path does not stay: the one before is in use again
    fn path_failed(&mut self, now: u64) {
        self.back = None;
        self.path.challenge = None;
        self.path.challenge_pending = false;
        match self.old_path.take() {
            Some(old) => {
                // the path it was on, with its MTU and its search as they stood (the congestion
                // controller's datagram size its MTU again)
                self.path = old;
                // (what came on it is answered as anything on the path in use)
                let room = MAX_RESPONSES.saturating_sub(self.responses.len());
                let addr = self.path.addr;
                self.responses.extend(self.old_answers.drain(..).take(room).map(|d| (addr, d)));
                self.path_gen += 1;
                // its congestion state, RTT and their generation as they were, with the bytes of
                // its own still in flight (what went on the failed path moves nothing of them);
                // a move on the same host kept one state all along
                if let Some((cc, rtt, g)) = self.old_cc.take() {
                    self.cc = cc;
                    self.rtt = rtt;
                    self.cc_gen = g;
                }
                self.mtu_probe = None;
                self.cc.max_datagram = self.path.mtu;
                self.path_decided(false);
                self.events.push_back(Event::PathFailed(self.path.addr));
            }
            None if !self.path.validated => self.fail(NO_ERROR, "no path to the peer", now),
            // it stays on the new path: the kept ID goes
            None => {
                self.old_cc = None;
                self.path_decided(true);
            }
        }
    }

    /// the path left while a move is checked, with room in its congestion window for a datagram:
    /// its address and the connection ID to use there -- the one kept for it, the one in use when
    /// the move took no other
    fn left(&self) -> Option<(Addr, &[u8])> {
        let old = self.old_path.as_ref()?;
        if !self.old_cc.as_ref().map_or(&self.cc, |c| &c.0).can_send(MIN_DATAGRAM) || self.one_rtt.is_none() || self.dcid_gone {
            return None;
        }
        let cid: &[u8] = if self.moving {
            let kept = self.kept_dcid?;
            &self.remote_cids.iter().find(|c| c.seq == kept)?.cid
        } else {
            &self.dcid
        };
        Some((old.addr, cid))
    }

    /// the congestion state packets of `cc_gen` count in: the one in use, the one a move may go back
    /// to (None: of a path left for good, nothing counts them)
    fn account(&mut self, cc_gen: u64) -> Option<&mut Congestion> {
        if cc_gen == self.cc_gen {
            return Some(&mut self.cc);
        }
        self.old_cc.as_mut().filter(|o| o.2 == cc_gen).map(|o| &mut o.0)
    }

    /// a packet out of flight without a say for the window
    fn uncount(&mut self, p: &SentPacket) {
        if let Some(cc) = self.account(p.cc_gen) {
            cc.on_discarded(p);
        }
    }

    /// the next PATH_CHALLENGE on the path the peer left: when it goes, where to and with which
    /// connection ID
    fn back_due(&self) -> Option<(u64, Addr, &[u8])> {
        let at = self.back.as_ref()?.next;
        self.left().map(|(to, cid)| (at, to, cid))
    }

    /// the 1-RTT key is as good as used up: what is left of it is for the close
    fn key_spent(&self) -> bool {
        self.one_rtt.as_ref().is_some_and(|k| k.tx_count >= crypto::confidentiality_limit(k.suite).saturating_sub(AEAD_CLOSE_ROOM))
    }

    /// the next datagram to send by the socket a client used before its move (None: nothing now):
    /// the PATH_RESPONSEs to the PATH_CHALLENGEs that came there (next_on_old_socket), and nothing
    /// else, so the server does not take the client to be back there (RFC 9000 9.1)
    pub fn send_old(&mut self, buf: &mut [u8], now: u64) -> Option<(usize, Addr)> {
        if self.old_answers.is_empty() || buf.len() < MIN_DATAGRAM || !matches!(self.state, State::Established) || self.key_spent() {
            return None;
        }
        let (to, cid) = self.left().map(|(to, cid)| (to, Vec::from(cid)))?;
        let mut payload = Vec::new();
        for d in core::mem::take(&mut self.old_answers) {
            frame::put(&mut payload, &Frame::PathResponse(d));
        }
        let dg = self.build_lone(&cid, payload, buf.len(), Sent::Aside, now);
        let n = dg.len().min(buf.len());
        buf[..n].copy_from_slice(&dg[..n]);
        (n > 0).then_some((n, to))
    }

    fn on_ack(&mut self, space: usize, ranges: &[(u64, u64)], delay: u64, now: u64) -> Result<(), (u64, &'static str)> {
        let Some(&(_, largest)) = ranges.first() else { return Ok(()) };
        if largest >= self.spaces[space].next_pn {
            return Err((PROTOCOL_VIOLATION, "an ACK of a packet never sent"));
        }
        let ack_delay = if space == APP {
            // scaled without overflow (a huge field saturates, then the cap holds once confirmed)
            let d = delay.saturating_mul(1u64 << self.peer_ack_exp.min(63));
            if self.confirmed { d.min(self.peer_max_ack_delay) } else { d }
        } else {
            0
        };
        let r = self.spaces[space].flight.on_ack(ranges, ack_delay, now, &mut self.rtt, self.cc_gen);
        // every packet the ACK names counts for the runs of losses, one declared lost already too
        self.spaces[space].flight.note_acked(ranges, r.lost.iter().map(|(pn, _)| *pn).min());
        self.cross.acked(space, ranges);
        // packets it names that were declared lost before: their send times count as
        // acknowledged too (a late ACK breaks runs of losses across the spaces), an ACK of
        // nothing else as well
        for t in self.spaces[space].flight.take_late(ranges) {
            self.acked_times.insert(t, t.saturating_add(1));
        }
        // (one acknowledged whose record was let go, an ACK-only packet's, counts all the same)
        if !r.new {
            return Ok(());
        }
        if space == HANDSHAKE && !self.server {
            self.address_validated_by_peer = true;
        }
        if !(space == INITIAL && !self.server) {
            self.pto_count = 0;
        }
        let first_tx = self.one_rtt.as_ref().and_then(|k| k.tx_first);
        for (_, p) in &r.acked {
            self.acked_times.insert(p.time, p.time.saturating_add(1));
        }
        for (pn, p) in &r.acked {
            if space == APP && first_tx.is_some_and(|f| *pn >= f) {
                if let Some(k) = self.one_rtt.as_mut() {
                    k.tx_acked = true;
                }
            }
            // one of an earlier path leaves that one's count and grows no window
            if p.cc_gen == self.cc_gen && !p.aside() {
                self.cc.on_acked(p);
            } else {
                self.uncount(p);
            }
            for f in &p.frames {
                self.on_frame_acked(space, f);
            }
        }
        if !r.lost.is_empty() {
            // of packets of this path's congestion state only, none acknowledged between them in
            // the space (by number) or in any (by send time)
            let here: Vec<(u64, SentPacket)> = r.lost.iter().filter(|(_, p)| p.cc_gen == self.cc_gen).cloned().collect();
            let pc = self.persistent_over(space, &here).is_some();
            let lost_from = r.lost.iter().map(|(_, p)| p.time).min();
            self.on_lost(space, r.lost, now);
            if pc {
                self.cc.on_persistent();
            }
            self.prune_acked_times(lost_from);
        } else {
            self.prune_acked_times(None);
        }
        Ok(())
    }

    /// each space's span of lost send times let go (Space::lost_unknown_between)
    fn evicted_spans(&self) -> [Option<(u64, u64)>; 3] {
        [self.spaces[0].flight.lost_evicted, self.spaces[1].flight.lost_evicted, self.spaces[2].flight.lost_evicted]
    }

    /// acknowledged send times below the earliest packet in flight, the earliest loss a later one
    /// may still pair with and this ACK's earliest loss count no more
    fn prune_acked_times(&mut self, lost: Option<u64>) {
        for s in self.spaces.iter_mut() {
            s.flight.trim_run();
        }
        // a loss pairs with a later one of another space only before the next packet acknowledged of
        // any: with none in flight up to there it is done
        if self.cross.earliest().is_some() {
            let (times, spaces) = (&self.acked_times, &self.spaces);
            self.cross.trim(&|t| {
                let l = &times.list;
                let next = l.get(l.partition_point(|r| r.1 <= t.saturating_add(1))).map(|r| r.0.max(t + 1));
                next.is_some_and(|a| !spaces.iter().any(|s| s.flight.sent.values().any(|p| p.time > t && p.time <= a)))
            });
        }
        // (a space's first packet in flight is its earliest sent: numbers and times go up together)
        let floor = self.spaces.iter().flat_map(|s| [s.flight.sent.values().next().map(|p| p.time), s.flight.live_run_time()]).flatten().chain(lost).chain(self.cross.earliest()).min();
        match floor {
            Some(f) => {
                self.acked_times.remove(0, f);
                // a late ACK of a packet lost before the floor breaks nothing that counts
                for s in self.spaces.iter_mut() {
                    s.flight.lost_times.retain(|_, t| *t >= f);
                    if s.flight.lost_evicted.is_some_and(|(_, hi)| hi < f) {
                        s.flight.lost_evicted = None;
                    }
                }
            }
            None => {
                self.acked_times = Ranges::new();
                for s in self.spaces.iter_mut() {
                    s.flight.lost_times.clear();
                    s.flight.lost_evicted = None;
                }
            }
        }
    }

    /// persistent congestion over this loss and the earlier ones, of the space and, while there are
    /// several, of the others -> the send times of the two losses that establish it
    fn persistent_over(&mut self, space: usize, lost: &[(u64, SentPacket)]) -> Option<(u64, u64)> {
        // max_ack_delay in every space, unlike the PTO's (RFC 9002 7.6.1)
        let duration = recovery::persistent_duration(&self.rtt, self.peer_max_ack_delay);
        let first = self.rtt.first;
        let spans = self.evicted_spans();
        let times = &self.acked_times;
        let broken = |a, b| acked_in(times, &spans, a, b);
        let mut found = self.spaces[space].flight.persistent_over(lost, first, duration, &broken);
        let state = self.cc_gen;
        if found.is_some() {
            self.cross.judged(state);
        } else if self.initial.is_some() || self.handshake.is_some() {
            found = self.cross.over(space, lost, first, duration, &broken);
            if found.is_some() {
                for s in self.spaces.iter_mut() {
                    s.flight.judged(state);
                }
            }
        }
        found
    }

    fn on_frame_acked(&mut self, space: usize, f: &Sent) {
        match f {
            Sent::Crypto { offset, len, .. } => {
                self.spaces[space].crypto_tx.on_acked(*offset, *len, false);
            }
            Sent::Stream { id, offset, len, fin } => {
                let id = *id;
                if let Some(s) = self.streams.get_mut(&id) {
                    if let Some(send) = s.send.as_mut() {
                        let freed = send.on_acked(*offset, *len, *fin);
                        if freed > 0 && s.blocked_write {
                            s.blocked_write = false;
                            self.events.push_back(Event::Writable(id));
                        }
                    }
                    self.gc(id);
                }
            }
            Sent::ResetStream(id) => {
                let id = *id;
                if let Some(send) = self.streams.get_mut(&id).and_then(|s| s.send.as_mut()) {
                    send.reset_acked = true;
                }
                self.gc(id);
            }
            Sent::Ack(ranges) => {
                let s = &mut self.spaces[space];
                for &(lo, hi) in ranges {
                    s.acked.insert(lo, hi + 1);
                }
            }
            // an MTU probe of the path in use (one of a path left behind says nothing of it)
            Sent::MtuProbe(size, on) if *on == self.path_gen => {
                self.path.mtu = self.path.mtu.max(*size);
                self.cc.max_datagram = self.path.mtu;
                self.mtu_probe = None;
                self.path.mtu_index = PROBE_SIZES.len();
            }
            Sent::NewConnectionId(seq) => {
                if let Some(c) = self.local_cids.iter_mut().find(|c| c.seq == *seq) {
                    c.announced = true;
                }
            }
            _ => {}
        }
    }

    fn on_lost(&mut self, space: usize, lost: Vec<(u64, SentPacket)>, now: u64) {
        let mut newest: Option<u64> = None;
        for (_, p) in &lost {
            self.stats.lost_packets += 1;
            self.uncount(p);
            // a loss on an earlier path says nothing of this one's congestion
            if p.in_flight && !p.no_sign() && p.cc_gen == self.cc_gen {
                newest = Some(newest.map_or(p.time, |n| n.max(p.time)));
            }
            for f in &p.frames {
                self.requeue(space, f);
            }
        }
        if let Some(t) = newest {
            self.cc.on_congestion(t, now);
        }
    }

    /// what a lost packet carried, to send again
    fn requeue(&mut self, space: usize, f: &Sent) {
        match f {
            Sent::Crypto { offset, len, .. } => self.spaces[space].crypto_tx.on_lost(*offset, *len, false),
            Sent::Stream { id, offset, len, fin } => {
                if let Some(send) = self.streams.get_mut(id).and_then(|s| s.send.as_mut()) {
                    send.on_lost(*offset, *len, *fin);
                }
            }
            Sent::ResetStream(id) => {
                if let Some(send) = self.streams.get_mut(id).and_then(|s| s.send.as_mut()) {
                    if !send.reset_acked {
                        send.reset_pending = true;
                    }
                }
            }
            Sent::StopSending(id) => {
                if let Some(recv) = self.streams.get_mut(id).and_then(|s| s.recv.as_mut()) {
                    if !recv.all_in() {
                        recv.stop_pending = true;
                    }
                }
            }
            Sent::MaxData => self.max_data_pending = true,
            Sent::MaxStreamData(id) => {
                if let Some(recv) = self.streams.get_mut(id).and_then(|s| s.recv.as_mut()) {
                    if recv.final_size.is_none() {
                        recv.max_pending = true;
                    }
                }
            }
            Sent::MaxStreams(bidi) => self.max_streams_pending[!*bidi as usize] = true,
            Sent::DataBlocked => {}
            // lost while the stream is still blocked: it goes again (RFC 9000 13.3)
            Sent::StreamDataBlocked(id) => {
                if let Some(x) = self.streams.get_mut(id).and_then(|s| s.send.as_mut()) {
                    if x.pending_blocked() {
                        x.blocked_at = None;
                    }
                }
            }
            Sent::StreamsBlocked(_) => {}
            Sent::NewConnectionId(seq) => {
                if let Some(c) = self.local_cids.iter_mut().find(|c| c.seq == *seq) {
                    c.announced = false;
                }
            }
            Sent::RetireConnectionId(seq) => {
                if !self.retire_pending.contains(seq) {
                    self.retire_pending.push(*seq);
                }
            }
            Sent::HandshakeDone => self.handshake_done_pending = true,
            // a lost NEW_TOKEN goes again (RFC 9000 13.3), unless the connection is ending
            Sent::NewToken(t) => {
                if !self.is_closing() && self.new_tokens.len() < 4 {
                    self.new_tokens.push(t.clone());
                }
            }
            Sent::Ack(_) | Sent::Ping | Sent::PathResponse | Sent::Aside => {}
            Sent::MtuProbe(_, on) if *on != self.path_gen => {}
            Sent::MtuProbe(..) => {
                if let Some((size, n)) = self.mtu_probe.take() {
                    if n >= 2 {
                        self.path.mtu_index += 1;
                    } else {
                        self.mtu_probe = Some((size, n));
                    }
                }
            }
            Sent::PathChallenge => {
                if self.path.challenge.is_some() {
                    self.path.challenge_pending = true;
                }
            }
        }
    }

    // ------------------------------------------------------------------ the handshake

    /// what the handshake gave after its last bytes: secrets, messages to send, the peer's
    /// parameters, the end of the handshake
    fn handshake_progress(&mut self, now: u64) -> Result<(), (u64, &'static str)> {
        while let Some(s) = self.tls.secret() {
            self.install(s)?;
        }
        for (level, space) in [(Level::Initial, INITIAL), (Level::Handshake, HANDSHAKE), (Level::App, APP)] {
            let out = self.tls.write(level);
            if !out.is_empty() {
                self.spaces[space].crypto_tx.write(&out, usize::MAX);
            }
        }
        if self.peer_params.is_none() {
            if let Some(b) = self.tls.peer_params() {
                self.apply_peer_params(&b)?;
            }
        }
        // 0-RTT refused before the handshake is done (after a HelloRetryRequest): nothing more
        // goes in it -- what it carried goes again under 1-RTT once the handshake is (RFC 9001
        // 4.6.2, 5.6)
        if !self.server && self.early == Early::Offered && self.early_tx.is_some() && self.tls.early().0 == Early::Rejected {
            self.early_tx = None;
        }
        if self.state == State::Handshake && self.tls.complete() {
            if self.tls.alpn().is_none() {
                return Err((CRYPTO_ERROR + 120, "no application protocol (ALPN)"));
            }
            self.state = State::Established;
            if let Some(s) = self.pending_rx.take() {
                self.install(s)?;
            }
            if !self.server {
                let (e, _) = self.tls.early();
                if self.early == Early::Offered {
                    // taken: the server's limits now none below the remembered ones (the early
                    // data was sent under those)
                    if e == Early::Accepted {
                        if let (Some(old), Some(new)) = (self.early_params.as_ref(), self.peer_params.as_ref()) {
                            let lowered = new.initial_max_data < old.initial_max_data
                                || new.initial_max_stream_data_bidi_local < old.initial_max_stream_data_bidi_local
                                || new.initial_max_stream_data_bidi_remote < old.initial_max_stream_data_bidi_remote
                                || new.initial_max_stream_data_uni < old.initial_max_stream_data_uni
                                || new.initial_max_streams_bidi < old.initial_max_streams_bidi
                                || new.initial_max_streams_uni < old.initial_max_streams_uni
                                || new.active_connection_id_limit < old.active_connection_id_limit;
                            if lowered {
                                return Err((PROTOCOL_VIOLATION, "0-RTT taken with limits below the remembered ones"));
                            }
                        }
                    }
                    self.early = e;
                    self.events.push_back(Event::EarlyData(e));
                    if e == Early::Rejected {
                        self.early_rejected();
                    }
                }
                self.early_tx = None;
                // 1-RTT from here: the server's limits that waited (0-RTT taken; a refused one
                // set them already)
                if core::mem::take(&mut self.limits_waiting) {
                    if let Some(p) = self.peer_params.clone() {
                        self.apply_limits(&p);
                    }
                }
            }
            self.events.push_back(Event::Connected);
            if self.server {
                // the handshake is confirmed at the server when it completes (RFC 9001 4.1.2)
                self.handshake_done_pending = true;
                self.on_confirmed();
            }
        }
        self.retry_undecryptable(now)
    }

    fn install(&mut self, s: Secret) -> Result<(), (u64, &'static str)> {
        let keys = || Keys::new(s.suite, &s.secret).ok_or((INTERNAL_ERROR, "keys of an unknown suite"));
        match (s.level, s.write) {
            (Level::Handshake, w) => {
                let k = keys()?;
                let p = self.handshake.get_or_insert(Pair { rx: None, tx: None });
                if w {
                    p.tx = Some(k);
                    // a client drops its Initial keys when it first sends a Handshake packet; done
                    // here (RFC 9001 4.9.1)
                } else {
                    p.rx = Some(k);
                }
            }
            (Level::Early, true) => self.early_tx = Some(keys()?),
            (Level::Early, false) => self.early_rx = Some(keys()?),
            (Level::App, false) => {
                // a server reads 1-RTT only once the handshake is complete (RFC 9001 5.7)
                if self.server && !self.tls.complete() {
                    self.pending_rx = Some(s);
                    return Ok(());
                }
                match self.pending_tx.take() {
                    Some(tx) => self.make_one_rtt(&s, &tx)?,
                    None => self.pending_rx = Some(s),
                }
            }
            (Level::App, true) => match self.pending_rx.take() {
                Some(rx) if !self.server || self.tls.complete() => self.make_one_rtt(&rx, &s)?,
                Some(rx) => {
                    self.pending_rx = Some(rx);
                    self.pending_tx = Some(s);
                }
                None => self.pending_tx = Some(s),
            },
            (Level::Initial, _) => {}
        }
        Ok(())
    }

    fn make_one_rtt(&mut self, rx: &Secret, tx: &Secret) -> Result<(), (u64, &'static str)> {
        let e = (INTERNAL_ERROR, "keys of an unknown suite");
        let suite = rx.suite;
        let next = crypto::next_secret(suite, &rx.secret);
        let k = OneRtt {
            suite,
            rx_hp: HeaderKey::new(suite, &rx.secret).ok_or(e)?,
            tx_hp: HeaderKey::new(tx.suite, &tx.secret).ok_or(e)?,
            rx_secret: rx.secret.clone(),
            tx_secret: tx.secret.clone(),
            rx: PacketKey::new(suite, &rx.secret).ok_or(e)?,
            rx_next: PacketKey::new(suite, &next).ok_or(e)?,
            rx_prev: None,
            tx: PacketKey::new(tx.suite, &tx.secret).ok_or(e)?,
            rx_phase: false,
            tx_phase: false,
            rx_first: None,
            tx_first: None,
            tx_acked: false,
            tx_count: 0,
        };
        let mut next = next;
        ::crypto::zeroize(&mut next);
        self.one_rtt = Some(k);
        Ok(())
    }

    /// the server's transport parameters
    fn apply_peer_params(&mut self, b: &[u8]) -> Result<(), (u64, &'static str)> {
        let p = Params::decode(b, !self.server).map_err(|e| (TRANSPORT_PARAMETER_ERROR, e.0))?;
        // the connection IDs both sides saw (RFC 9000 7.3)
        let peer_scid = self.remote_cids.iter().find(|c| c.seq == 0).map(|c| c.cid.clone()).unwrap_or_default();
        if p.initial_scid.as_deref() != Some(peer_scid.as_slice()) {
            return Err((PROTOCOL_VIOLATION, "initial_source_connection_id is not the peer's Source Connection ID"));
        }
        if !self.server {
            if p.original_dcid.as_deref() != Some(self.odcid.as_slice()) {
                return Err((PROTOCOL_VIOLATION, "original_destination_connection_id is not ours"));
            }
            if p.retry_scid != self.retry_scid {
                return Err((PROTOCOL_VIOLATION, "retry_source_connection_id does not match the Retry"));
            }
            if let Some(t) = p.stateless_reset_token {
                if let Some(c) = self.remote_cids.iter_mut().find(|c| c.seq == 0) {
                    c.token = Some(t);
                }
            }
            if let Some(pa) = &p.preferred_address {
                self.preferred = Some(pa.clone());
            }
        }
        self.take_limits(&p);
        self.peer_idle_ms = p.max_idle_timeout;
        self.peer_max_ack_delay = p.max_ack_delay * 1000;
        self.peer_ack_exp = p.ack_delay_exponent;
        self.peer_cid_limit = p.active_connection_id_limit;
        self.peer_max_udp = p.max_udp_payload_size;
        self.peer_no_migration = p.disable_active_migration;
        self.peer_params = Some(p);
        Ok(())
    }

    /// the peer's limits from its transport parameters: now, or for a client still sending 0-RTT
    /// once the handshake is done -- 0-RTT keeps to the remembered ones, the new ones apply to
    /// 1-RTT (RFC 9000 7.4.1)
    fn take_limits(&mut self, p: &Params) {
        if !self.server && self.early_tx.is_some() && self.one_rtt.is_none() {
            self.limits_waiting = true;
        } else {
            self.apply_limits(p);
        }
    }

    /// (tests) the peer's transport parameters raise its stream windows to `window`, as if they
    /// came now (a client in 0-RTT: they wait for 1-RTT)
    #[doc(hidden)]
    pub fn test_take_limits(&mut self, window: u64) {
        let p = Params { initial_max_stream_data_bidi_local: window, initial_max_stream_data_bidi_remote: window, initial_max_stream_data_uni: window, ..Params::default() };
        self.take_limits(&p);
    }

    /// the peer's flow-control and stream limits from its transport parameters (none goes down)
    fn apply_limits(&mut self, p: &Params) {
        self.peer_max_bidi = self.peer_max_bidi.max(p.initial_max_streams_bidi);
        self.peer_max_uni = self.peer_max_uni.max(p.initial_max_streams_uni);
        self.tx_max_data = self.tx_max_data.max(p.initial_max_data);
        self.peer_stream_bidi = p.initial_max_stream_data_bidi_remote;
        self.peer_stream_uni = p.initial_max_stream_data_uni;
        self.peer_stream_bidi_local = p.initial_max_stream_data_bidi_local;
        let server = self.server;
        for (id, s) in self.streams.iter_mut() {
            if let Some(send) = s.send.as_mut() {
                let ours = stream::by_server(*id) == server;
                let m = if !ours { p.initial_max_stream_data_bidi_local } else if stream::is_uni(*id) { p.initial_max_stream_data_uni } else { p.initial_max_stream_data_bidi_remote };
                send.max = send.max.max(m);
            }
        }
    }

    fn on_confirmed(&mut self) {
        if self.confirmed {
            return;
        }
        self.confirmed = true;
        self.address_validated_by_peer = true;
        self.drop_space(INITIAL);
        self.drop_space(HANDSHAKE);
        // (one space from here on: its own runs say it all)
        self.cross.clear();
        self.issue_cids();
        self.path.mtu_index = self.mtu_start();
    }

    /// where a path's MTU search begins: the largest probe size the peer takes (none without
    /// mtu_discovery, or a peer that takes less than the smallest)
    fn mtu_start(&self) -> usize {
        if self.cfg.mtu_discovery && self.peer_max_udp as usize >= PROBE_SIZES[1] {
            PROBE_SIZES.iter().position(|s| *s as u64 <= self.peer_max_udp).unwrap_or(PROBE_SIZES.len())
        } else {
            PROBE_SIZES.len()
        }
    }

    /// a client's 0-RTT the server refused: its packets are lost, without blame (RFC 9001 4.6.2),
    /// and what the client assumed from the session goes.  The limits are the server's
    /// parameters now, not the larger of them and the remembered ones (RFC 9000 7.4.1 holds a
    /// server to those only when it takes the 0-RTT); nothing of the early data reached it, so
    /// the connection's and each stream's flow-control count start again from 0 (the data goes
    /// again within the new windows), and a stream of ours above the new limit waits for
    /// MAX_STREAMS (fill)
    fn early_rejected(&mut self) {
        let lost = self.spaces[APP].flight.discard();
        for p in lost {
            self.uncount(&p);
            for f in &p.frames {
                self.requeue(APP, f);
            }
        }
        let Some(p) = self.peer_params.clone() else { return };
        self.peer_max_bidi = p.initial_max_streams_bidi;
        self.peer_max_uni = p.initial_max_streams_uni;
        self.tx_max_data = p.initial_max_data;
        self.tx_data = 0;
        self.data_blocked_at = None;
        let server = self.server;
        for (id, s) in self.streams.iter_mut() {
            if let Some(send) = s.send.as_mut() {
                let ours = stream::by_server(*id) == server;
                send.max = if !ours { p.initial_max_stream_data_bidi_local } else if stream::is_uni(*id) { p.initial_max_stream_data_uni } else { p.initial_max_stream_data_bidi_remote };
                send.sent_max = 0;
                send.blocked_at = None;
                // a stream reset under 0-RTT: none of its data reached the server and none
                // goes again, so its final size is 0 (not what 0-RTT had sent)
                if let Some((code, _)) = send.reset {
                    send.reset = Some((code, 0));
                    send.reset_pending = true;
                    send.reset_acked = false;
                }
            }
        }
    }

    /// a stream of ours above the peer's limit (opened in 0-RTT under a remembered one the
    /// server then no longer granted): nothing of it goes until MAX_STREAMS lets it
    fn over_limit(&self, id: u64) -> bool {
        stream::by_server(id) == self.server && (id >> 2) >= if stream::is_uni(id) { self.peer_max_uni } else { self.peer_max_bidi }
    }

    /// what a space had in flight goes with its keys (its span of lost times let go stays)
    fn discard_flight(&mut self, space: usize) {
        for p in self.spaces[space].flight.discard() {
            self.uncount(&p);
        }
        self.cross.drop_space(space);
    }

    /// the keys of a space go, and what it had in flight (RFC 9002 6.4)
    fn drop_space(&mut self, space: usize) {
        let had = match space {
            INITIAL => self.initial.take().is_some(),
            HANDSHAKE => self.handshake.take().is_some(),
            _ => false,
        };
        if !had {
            return;
        }
        self.discard_flight(space);
        let s = &mut self.spaces[space];
        s.crypto_tx = SendStream::new(u64::MAX);
        s.unacked = 0;
        s.ack_now = false;
        s.ack_at = None;
        s.probes = 0;
        self.pto_count = 0;
        if space == INITIAL {
            if let Some(d) = self.initial_dcid.take() {
                if !self.local_cids.iter().any(|c| c.cid == d) {
                    self.events.push_back(Event::CidRetired(d));
                }
            }
        }
    }

    // ------------------------------------------------------------------ closing

    fn fail(&mut self, code: u64, why: &'static str, now: u64) {
        if self.is_closing() {
            return;
        }
        self.enter_closing(false, code, 0, why.as_bytes(), now);
        self.events.push_back(Event::Closed { app: false, code, reason: String::from(why), by_peer: false });
    }

    fn enter_closing(&mut self, app: bool, code: u64, frame_type: u64, reason: &[u8], now: u64) {
        let reason = Vec::from(&reason[..reason.len().min(256)]);
        self.close = Some((app, code, frame_type, reason));
        self.close_due = true;
        self.state = State::Closing(now + 3 * self.pto_duration());
    }

    // ------------------------------------------------------------------ sending

    /// the next datagram -> its length in `buf` and the address it goes to (None: nothing now;
    /// timeout() says when to look again)
    pub fn send(&mut self, buf: &mut [u8], now: u64) -> Option<(usize, Addr)> {
        match self.state {
            State::Closed | State::Draining(_) => return None,
            // no connection ID of the peer's to use: a new one comes first
            _ if self.dcid_gone => return None,
            State::Closing(_) => {
                if !self.close_due {
                    return None;
                }
                // on a path not validated yet the close keeps to the anti-amplification budget
                // too (RFC 9000 8.1): one that does not fit waits for the peer's next datagram
                let room = buf.len().min(self.path.allowance());
                // a client's close in an Initial goes only in 1200 bytes (RFC 9000 14.1): into
                // a smaller buffer none, and it stays due for a call with room
                if !self.server && self.initial.as_ref().is_some_and(|k| k.tx.is_some()) && room < MIN_DATAGRAM {
                    return None;
                }
                // a key used up (its confidentiality limit) seals nothing more, a close neither
                // (RFC 9001 6.6: the connection is not used)
                if self.one_rtt.as_ref().is_some_and(|k| k.tx_count >= crypto::confidentiality_limit(k.suite)) {
                    return None;
                }
                let d = self.build_close(room);
                if d.is_empty() || d.len() > room {
                    return None;
                }
                self.close_due = false;
                let n = d.len();
                buf[..n].copy_from_slice(&d);
                if !self.path.validated {
                    self.path.sent += n as u64;
                }
                return Some((n, self.path.addr));
            }
            _ => {}
        }
        self.maybe_key_update();
        // the key's confidentiality limit (RFC 9001 6.6): a key update comes before it; where
        // none could go by AEAD_CLOSE_ROOM packets before it, the connection closes with
        // AEAD_LIMIT_REACHED while the key has room for that close
        if self.key_spent() {
            self.fail(AEAD_LIMIT_REACHED, "a key at its confidentiality limit, no key update possible", now);
            return self.send(buf, now);
        }
        // the probe of a preferred address: its PATH_CHALLENGE alone, with that address's
        // connection ID, once a PTO (padded to 1200 bytes, RFC 9000 8.2.1); in flight as any
        // packet, so within the congestion window (none: it waits for room)
        if self.one_rtt.is_some() && buf.len() >= MIN_DATAGRAM && self.cc.can_send(MIN_DATAGRAM) {
            if let Some((to, cid, d)) = self.probe.as_ref().filter(|p| now >= p.next && now < p.until).map(|p| (p.addr, p.cid.clone(), p.data)) {
                let pto = self.pto_duration();
                if let Some(p) = self.probe.as_mut() {
                    p.next = now + pto;
                }
                let mut payload = Vec::new();
                frame::put(&mut payload, &Frame::PathChallenge(d));
                let dg = self.build_lone(&cid, payload, buf.len(), Sent::Ping, now);
                let n = dg.len().min(buf.len());
                buf[..n].copy_from_slice(&dg[..n]);
                return (n > 0).then_some((n, to));
            }
        }
        // the path the peer left asked too, once a PTO until the new one is decided; its loss is
        // no congestion of the path in use (the old one is mostly gone for good), its ACK no
        // sample of it
        if buf.len() >= MIN_DATAGRAM {
            if let Some((to, cid)) = self.back_due().filter(|b| now >= b.0).map(|b| (b.1, Vec::from(b.2))) {
                let next = now + self.pto_duration();
                let mut d = [0u8; 8];
                self.rng.fill(&mut d);
                if let Some(b) = self.back.as_mut() {
                    b.next = next;
                    if b.tokens.len() >= MAX_TOKENS {
                        b.tokens.remove(0);
                    }
                    b.tokens.push(d);
                }
                let mut payload = Vec::new();
                frame::put(&mut payload, &Frame::PathChallenge(d));
                let dg = self.build_lone(&cid, payload, buf.len(), Sent::Aside, now);
                let n = dg.len().min(buf.len());
                buf[..n].copy_from_slice(&dg[..n]);
                return (n > 0).then_some((n, to));
            }
        }
        // PATH_RESPONSEs to an address that is not the path's go alone, all of them to it in one
        // datagram, padded only within 3 times what came from it (RFC 9000 8.1, 8.2.2); without
        // that budget none goes.  The datagram is in flight as any: with no room for it in the
        // congestion window the answers wait in their queue
        if let Some(to) = self.responses.iter().find(|r| r.0 != self.path.addr).map(|r| r.0) {
            let answers: Vec<[u8; 8]> = self.responses.iter().filter(|r| r.0 == to).map(|r| r.1).collect();
            let (mut go, mut wait) = (None, false);
            if self.one_rtt.is_some() {
                let budget = self.foreign.iter().find(|f| f.0 == to).map_or(0, |f| f.1.saturating_mul(3).saturating_sub(f.2));
                let mut payload = Vec::new();
                for d in answers {
                    frame::put(&mut payload, &Frame::PathResponse(d));
                }
                // the packet unpadded: header with the longest packet number, frames, tag
                let least = 1 + self.dcid.len() + 4 + payload.len() + 16;
                if budget >= least as u64 && buf.len() >= least {
                    let max = buf.len().min(budget.min(usize::MAX as u64) as usize);
                    // what build_lone makes of it: padded to 1200 bytes as far as max lets it
                    if self.cc.can_send(MIN_DATAGRAM.min(max).max(least)) {
                        go = Some((payload, max));
                    } else {
                        wait = true;
                    }
                }
            }
            if !wait {
                self.responses.retain(|r| r.0 != to);
            }
            if let Some((payload, max)) = go {
                let dcid = self.dcid.clone();
                let dg = self.build_lone(&dcid, payload, max, Sent::PathResponse, now);
                let n = dg.len().min(buf.len());
                buf[..n].copy_from_slice(&dg[..n]);
                if let Some(f) = self.foreign.iter_mut().find(|f| f.0 == to) {
                    f.2 = f.2.saturating_add(n as u64);
                }
                return (n > 0).then_some((n, to));
            }
        }
        let d = self.build_datagram(buf.len(), now)?;
        let n = d.len();
        // never past the buffer (build_datagram keeps to it; packets it would cut are lost and
        // go again)
        buf.get_mut(..n)?.copy_from_slice(&d);
        Some((n, self.path.addr))
    }

    /// a 1-RTT packet of one payload (padded to 1200 bytes) with the connection ID given: a
    /// PATH_RESPONSE to another address, a probe's PATH_CHALLENGE, one on the path the peer left
    /// It is ack-eliciting and in flight like any other (recorded with `sent`: nothing goes again
    /// when it is lost -- a probe has its own timer, a challenge comes again for a response)
    fn build_lone(&mut self, dcid: &[u8], mut payload: Vec<u8>, max: usize, sent: Sent, now: u64) -> Vec<u8> {
        let pn = self.spaces[APP].next_pn;
        let pn_len = packet::pn_len(pn, self.spaces[APP].flight.largest_acked);
        let hdr = 1 + dcid.len() + pn_len;
        let target = MIN_DATAGRAM.min(max);
        if hdr + payload.len() + 16 < target {
            payload.resize(target - hdr - 16, 0);
        }
        let b = Building { kind: Kind::Short, space: APP, pn, pn_len, payload, sent: Vec::new(), ack_eliciting: false };
        self.spaces[APP].next_pn += 1;
        let mut out = Vec::new();
        // sealed with the connection ID given (a probe's), the one in use kept
        let in_use = core::mem::replace(&mut self.dcid, Vec::from(dcid));
        self.seal(&b, &mut out);
        self.dcid = in_use;
        let size = out.len();
        // (on the path left: in its count, the pacer is the other's)
        let cc_gen = match &self.old_cc {
            Some(o) if sent == Sent::Aside => o.2,
            _ => self.cc_gen,
        };
        if sent == Sent::Aside {
            if let Some(cc) = self.account(cc_gen) {
                cc.in_flight += size;
            }
        } else {
            self.cc.on_sent(size, now, &self.rtt);
        }
        if !self.sent_since_recv {
            self.sent_since_recv = true;
            self.restart_idle(now);
        }
        self.spaces[APP].flight.on_sent(pn, SentPacket { time: now, size, ack_eliciting: true, in_flight: true, frames: alloc::vec![sent], cc_gen });
        self.stats.sent_packets += 1;
        out
    }

    fn build_close(&mut self, max: usize) -> Vec<u8> {
        let Some((app, code, ft, reason)) = self.close.clone() else { return Vec::new() };
        let mut out = Vec::new();
        // before the handshake is confirmed the close goes at each level the peer may read; the
        // application's close becomes APPLICATION_ERROR without its reason in Initial and
        // Handshake packets (RFC 9000 10.2.3)
        let levels: Vec<(Kind, usize)> = [
            (Kind::Initial, INITIAL, self.initial.as_ref().is_some_and(|k| k.tx.is_some())),
            (Kind::Handshake, HANDSHAKE, self.handshake.as_ref().is_some_and(|k| k.tx.is_some())),
            (Kind::Short, APP, self.one_rtt.is_some()),
        ]
        .iter()
        .filter(|l| l.2)
        .map(|l| (l.0, l.1))
        .collect();
        // within the path's MTU (1200 until its search found more): every packet planned before
        // any padding; what does not fit leaves the lowest levels out (the peer reads the highest
        // it has keys for)
        let limit = max.min(self.path.mtu);
        let mut planned: Vec<Building> = Vec::new();
        for (kind, space) in levels {
            let mut payload = Vec::new();
            let f = if kind != Kind::Short && app {
                Frame::Close { app: false, code: APPLICATION_ERROR, frame_type: 0, reason: &[] }
            } else {
                Frame::Close { app, code, frame_type: ft, reason: &reason }
            };
            frame::put(&mut payload, &f);
            let pn = self.spaces[space].next_pn;
            self.spaces[space].next_pn += 1;
            let pn_len = packet::pn_len(pn, self.spaces[space].flight.largest_acked);
            while payload.len() + pn_len < 4 {
                payload.push(0);
            }
            planned.push(Building { kind, space, pn, pn_len, payload, sent: Vec::new(), ack_eliciting: false });
        }
        while planned.len() > 1 && planned.iter().map(|b| self.packet_len(b)).sum::<usize>() > limit {
            planned.remove(0);
        }
        // a client's datagram with an Initial: 1200 bytes, the padding in the Initial
        if !self.server && planned.first().is_some_and(|b| b.kind == Kind::Initial) {
            let total: usize = planned.iter().map(|b| self.packet_len(b)).sum();
            let target = MIN_DATAGRAM.min(limit);
            if total < target {
                let first = &mut planned[0];
                first.payload.resize(first.payload.len() + target - total, 0);
            }
        }
        for b in &planned {
            if out.len() + self.packet_len(b) > max {
                break;
            }
            self.seal(b, &mut out);
        }
        out
    }

    /// the bytes a packet takes when sealed
    fn packet_len(&self, b: &Building) -> usize {
        let payload = b.payload.len() + 16;
        match b.kind {
            Kind::Short => 1 + self.dcid.len() + b.pn_len + payload,
            k => packet::long_header_len(k, self.dcid.len(), self.scid.len(), if k == Kind::Initial { self.retry_token.len() } else { 0 }, b.pn_len, payload) + b.pn_len + payload,
        }
    }

    /// seals a packet and appends it
    fn seal(&mut self, b: &Building, out: &mut Vec<u8>) {
        let start = out.len();
        let payload_len = b.payload.len() + 16;
        let pn_off = match b.kind {
            Kind::Short => {
                let phase = self.one_rtt.as_ref().is_some_and(|k| k.tx_phase);
                packet::short_header(out, &self.dcid, phase, b.pn, b.pn_len)
            }
            k => {
                let token: &[u8] = if k == Kind::Initial && !self.server { &self.retry_token } else { &[] };
                packet::long_header(out, k, &self.dcid, &self.scid, token, b.pn, b.pn_len, payload_len)
            }
        } - start;
        let hdr_len = out.len() - start;
        out.extend_from_slice(&b.payload);
        let (keys_packet, hp): (&PacketKey, &HeaderKey) = match b.kind {
            Kind::Initial => match self.initial.as_ref().and_then(|k| k.tx.as_ref()) {
                Some(k) => (&k.packet, &k.header),
                None => return out.truncate(start),
            },
            Kind::Handshake => match self.handshake.as_ref().and_then(|k| k.tx.as_ref()) {
                Some(k) => (&k.packet, &k.header),
                None => return out.truncate(start),
            },
            Kind::ZeroRtt => match self.early_tx.as_ref() {
                Some(k) => (&k.packet, &k.header),
                None => return out.truncate(start),
            },
            _ => match self.one_rtt.as_ref() {
                Some(k) => (&k.tx, &k.tx_hp),
                None => return out.truncate(start),
            },
        };
        let (hdr, body) = out[start..].split_at_mut(hdr_len);
        let tag = keys_packet.seal(b.pn, hdr, body);
        out.extend_from_slice(&tag);
        packet::protect(&mut out[start..], pn_off, b.pn_len, hp);
        if b.kind == Kind::Short {
            if let Some(k) = self.one_rtt.as_mut() {
                k.tx_count += 1;
                if k.tx_first.is_none() {
                    k.tx_first = Some(b.pn);
                }
            }
        }
    }

    fn build_datagram(&mut self, max: usize, now: u64) -> Option<Vec<u8>> {
        let limit = max.min(self.path.mtu).min(self.path.allowance());
        if limit < MIN_SEND {
            return None;
        }
        let probe = self.spaces.iter().any(|s| s.probes > 0);
        let paced = now < self.cc.pace_at() && !probe;
        // the packets that elicit ACKs in flight are bounded too (MAX_IN_FLIGHT_PACKETS: their
        // records, the work of each ACK and PTO); ACKs and probes still go, an ACK frees room
        let in_flight: usize = self.spaces.iter().map(|s| s.flight.ack_eliciting_in_flight).sum();
        // (room for a datagram as large as this one may be: less than the path's MTU while its
        // address is not validated)
        let cc_ok = probe || (self.cc.can_send(limit) && !paced && in_flight < recovery::MAX_IN_FLIGHT_PACKETS);
        let mut packets: Vec<Building> = Vec::new();
        let mut used = 0;
        let levels: [(Kind, usize); 3] = [(Kind::Initial, INITIAL), (Kind::Handshake, HANDSHAKE), (Kind::Short, APP)];
        for (mut kind, space) in levels {
            let has_tx = match kind {
                Kind::Initial => self.initial.as_ref().is_some_and(|k| k.tx.is_some()),
                Kind::Handshake => self.handshake.as_ref().is_some_and(|k| k.tx.is_some()),
                _ => {
                    if self.one_rtt.is_some() {
                        true
                    } else if self.early_tx.is_some() {
                        kind = Kind::ZeroRtt;
                        true
                    } else {
                        false
                    }
                }
            };
            if !has_tx {
                continue;
            }
            // an Initial goes only in a datagram of 1200 bytes (RFC 9000 14.1): into a smaller
            // buffer none is built, so its data stays for a call with room (a server's
            // anti-amplification budget aside, which its padding keeps to)
            if kind == Kind::Initial && (max < MIN_DATAGRAM || (!self.server && limit < MIN_DATAGRAM)) {
                continue;
            }
            let pn = self.spaces[space].next_pn;
            let pn_len = packet::pn_len(pn, self.spaces[space].flight.largest_acked);
            let empty = Building { kind, space, pn, pn_len, payload: Vec::new(), sent: Vec::new(), ack_eliciting: false };
            let overhead = self.packet_len(&empty) + 2;
            if used + overhead + 8 > limit {
                break;
            }
            let room = limit - used - overhead;
            let mut b = empty;
            self.fill(&mut b, room, cc_ok, now);
            if b.payload.is_empty() {
                continue;
            }
            while b.payload.len() + b.pn_len < 4 {
                b.payload.push(0);
            }
            self.spaces[space].next_pn += 1;
            used += self.packet_len(&b);
            packets.push(b);
        }
        // held back by the pacer: when it lets the next packet go
        self.pace_wait = None;
        // (of any space with keys to send in: Initial and Handshake CRYPTO wait for the pacer too)
        let waiting = (self.initial.as_ref().is_some_and(|k| k.tx.is_some()) && self.has_eliciting(INITIAL))
            || (self.handshake.as_ref().is_some_and(|k| k.tx.is_some()) && self.has_eliciting(HANDSHAKE))
            || ((self.one_rtt.is_some() || self.early_tx.is_some()) && self.has_eliciting(APP));
        if paced && !packets.iter().any(|b| b.ack_eliciting) && waiting && self.cc.can_send(limit) {
            self.pace_wait = Some(self.cc.pace_at());
        }
        // an MTU probe alone in its datagram
        if packets.is_empty() {
            if let Some(b) = self.mtu_probe_packet(max, cc_ok) {
                packets.push(b);
            }
        }
        if packets.is_empty() {
            return None;
        }
        // a client's datagram with an Initial, a server's with an ack-eliciting Initial: 1200
        // bytes (RFC 9000 14.1); one with a PATH_CHALLENGE or PATH_RESPONSE too, as far as the
        // path's budget lets it (RFC 9000 8.2.1, 8.2.2)
        let path_frames = packets.iter().any(|b| b.sent.iter().any(|s| matches!(s, Sent::PathChallenge | Sent::PathResponse)));
        let pad = path_frames || packets.iter().any(|b| b.kind == Kind::Initial && (!self.server || b.ack_eliciting));
        let mut padded = None;
        if pad {
            let target = MIN_DATAGRAM.min(limit.max(used));
            for _ in 0..3 {
                let total: usize = packets.iter().map(|b| self.packet_len(b)).sum();
                if total >= target {
                    break;
                }
                if let Some(last) = packets.last_mut() {
                    let n = last.payload.len() + target - total;
                    last.payload.resize(n, 0);
                    padded = Some(packets.len() - 1);
                }
            }
        }
        let mut out = Vec::new();
        for (i, b) in packets.iter().enumerate() {
            let before = out.len();
            self.seal(b, &mut out);
            let size = out.len() - before;
            // ACK-only packets are not in flight, padded ones are (RFC 9002 2): their bytes
            // count for the window, though they set no PTO
            let in_flight = b.ack_eliciting || padded == Some(i);
            let sp = SentPacket { time: now, size, ack_eliciting: b.ack_eliciting, in_flight, frames: b.sent.clone(), cc_gen: self.cc_gen };
            if in_flight {
                self.cc.on_sent(size, now, &self.rtt);
            }
            if b.ack_eliciting {
                if !self.sent_since_recv {
                    self.sent_since_recv = true;
                    self.restart_idle(now);
                }
            }
            self.spaces[b.space].flight.on_sent(b.pn, sp);
            if self.spaces[b.space].probes > 0 && b.ack_eliciting {
                self.spaces[b.space].probes -= 1;
            }
            self.stats.sent_packets += 1;
        }
        // a client drops its Initial keys once it sends a Handshake packet (RFC 9001 4.9.1)
        if !self.server && packets.iter().any(|b| b.kind == Kind::Handshake) {
            self.drop_space(INITIAL);
        }
        if !self.path.validated {
            self.path.sent += out.len() as u64;
        }
        // a PATH_CHALLENGE of the path in a datagram of 1200 bytes: its answer proves the
        // smallest MTU as well as the address
        if let Some(d) = self.path.token_now.take() {
            if out.len() >= MIN_DATAGRAM {
                if let Some(t) = self.path.tokens.iter_mut().find(|t| t.0 == d) {
                    t.1 = true;
                }
            }
        }
        self.stats.sent_bytes += out.len() as u64;
        Some(out)
    }

    fn mtu_probe_packet(&mut self, max: usize, cc_ok: bool) -> Option<Building> {
        if !self.confirmed || !cc_ok || self.path.mtu_index >= PROBE_SIZES.len() || self.one_rtt.is_none() || !self.path.validated {
            return None;
        }
        let size = PROBE_SIZES[self.path.mtu_index];
        // the probe's own size within the congestion window (cc_ok looked at a datagram of the path's MTU)
        if size <= self.path.mtu || size > max || !self.cc.can_send(size) || self.mtu_probe.is_some_and(|p| p.0 == size && p.1 > 0 && self.spaces[APP].flight.sent.values().any(|s| s.frames.contains(&Sent::MtuProbe(size, self.path_gen)))) {
            return None;
        }
        let n = self.mtu_probe.map_or(0, |p| if p.0 == size { p.1 } else { 0 });
        self.mtu_probe = Some((size, n + 1));
        let pn = self.spaces[APP].next_pn;
        let pn_len = packet::pn_len(pn, self.spaces[APP].flight.largest_acked);
        let mut b = Building { kind: Kind::Short, space: APP, pn, pn_len, payload: alloc::vec![frame::PING as u8], sent: alloc::vec![Sent::MtuProbe(size, self.path_gen), Sent::Ping], ack_eliciting: true };
        let total = self.packet_len(&b);
        if total < size {
            b.payload.resize(b.payload.len() + size - total, 0);
        }
        self.spaces[APP].next_pn += 1;
        Some(b)
    }

    /// the frames of a packet within `room` bytes; `cc_ok`: ack-eliciting frames may go
    fn fill(&mut self, b: &mut Building, room: usize, cc_ok: bool, now: u64) {
        let space = b.space;
        let kind = b.kind;
        let left = |b: &Building| room.saturating_sub(b.payload.len());
        // ACK
        if kind != Kind::ZeroRtt {
            let s = &self.spaces[space];
            let send_ack = s.wants_ack(now) || (cc_ok && s.unacked > 0 && self.has_eliciting(space));
            if send_ack {
                let ranges = s.ack_ranges();
                if ranges.is_empty() {
                    // nothing left to report (all below the floor of an acknowledged ACK): the
                    // timer goes, or it would fire again and again for nothing
                    let s = &mut self.spaces[space];
                    s.unacked = 0;
                    s.ack_now = false;
                    s.ack_at = None;
                } else {
                    let delay = now.saturating_sub(s.largest_time) >> 3;
                    let mut r = ranges;
                    while !r.is_empty() && frame::ack_len(&r, delay) > left(b) {
                        r.pop();
                    }
                    if !r.is_empty() {
                        frame::put_ack(&mut b.payload, &r, delay);
                        b.sent.push(Sent::Ack(r.clone()));
                        let s = &mut self.spaces[space];
                        s.unacked = 0;
                        s.ack_now = false;
                        s.ack_at = None;
                    }
                }
            }
        }
        if !cc_ok {
            return;
        }
        let one_rtt = kind == Kind::Short;
        // PATH_CHALLENGE and PATH_RESPONSE of the path
        if one_rtt {
            if self.path.challenge_pending && self.path.challenge.is_some() && left(b) >= 9 {
                // data of its own each time it goes (again): its answer says which datagram
                // came through, a small one or one of 1200 bytes
                let mut d = [0u8; 8];
                self.rng.fill(&mut d);
                if let Some(c) = self.path.challenge.as_mut() {
                    c.0 = d;
                }
                if self.path.tokens.len() >= MAX_TOKENS {
                    self.path.tokens.remove(0);
                }
                self.path.tokens.push((d, false));
                self.path.token_now = Some(d);
                frame::put(&mut b.payload, &Frame::PathChallenge(d));
                b.sent.push(Sent::PathChallenge);
                b.ack_eliciting = true;
                self.path.challenge_pending = false;
                self.path.challenge_again = Some(now + self.pto_duration());
            }
            let addr = self.path.addr;
            while let Some(i) = self.responses.iter().position(|r| r.0 == addr) {
                if left(b) < 9 {
                    break;
                }
                let (_, d) = self.responses.remove(i);
                frame::put(&mut b.payload, &Frame::PathResponse(d));
                b.sent.push(Sent::PathResponse);
                b.ack_eliciting = true;
            }
        }
        // CRYPTO
        if kind != Kind::ZeroRtt {
            loop {
                let l = left(b);
                if l < 8 {
                    break;
                }
                let s = &self.spaces[space];
                let Some((off, len, _)) = s.crypto_tx.next(l - 8, u64::MAX) else { break };
                if len == 0 {
                    break;
                }
                let hl = frame::crypto_header_len(off, len);
                let len = len.min(l.saturating_sub(hl));
                if len == 0 {
                    break;
                }
                frame::put_crypto_header(&mut b.payload, off, len);
                self.spaces[space].crypto_tx.data(off, len, &mut b.payload);
                self.spaces[space].crypto_tx.on_sent(off, len, false);
                b.sent.push(Sent::Crypto { level: space, offset: off, len: len as u64 });
                b.ack_eliciting = true;
            }
        }
        if space == APP {
            self.fill_app(b, room, one_rtt);
        }
        // a probe that found nothing to carry: PING
        if self.spaces[space].probes > 0 && !b.ack_eliciting && left(b) >= 1 {
            b.payload.push(frame::PING as u8);
            b.sent.push(Sent::Ping);
            b.ack_eliciting = true;
        }
    }

    fn has_eliciting(&self, space: usize) -> bool {
        let s = &self.spaces[space];
        !s.crypto_tx.next(1, u64::MAX).is_none() || s.probes > 0 || (space == APP && (self.stream_sendable() || self.handshake_done_pending || self.control_pending() || self.path_pending()))
    }

    /// stream data that can go now: within the peer's stream limit (not a stream above it),
    /// the stream's window and, for bytes never sent, the connection's credit; a FIN
    fn stream_sendable(&self) -> bool {
        let credit = self.tx_max_data.saturating_sub(self.tx_data);
        self.streams.iter().any(|(id, s)| !self.over_limit(*id) && s.send.as_ref().is_some_and(|x| x.next(1, credit).is_some()))
    }

    /// a PATH_CHALLENGE or PATH_RESPONSE waits for a 1-RTT packet on the path in use
    fn path_pending(&self) -> bool {
        self.one_rtt.is_some() && ((self.path.challenge_pending && self.path.challenge.is_some()) || self.responses.iter().any(|r| r.0 == self.path.addr))
    }

    /// control frames of the application space wait to go (flow control, limits, connection
    /// IDs, tokens): a packet is due for them, the pacer's timer too
    fn control_pending(&self) -> bool {
        self.max_data_pending
            || self.max_streams_pending.iter().any(|p| *p)
            || self.streams_blocked_pending.iter().any(|p| p.is_some())
            || self.data_blocked_pending.is_some()
            || self.streams.iter().any(|(id, s)| !self.over_limit(*id) && (s.recv.as_ref().is_some_and(|r| r.max_pending || r.stop_pending) || s.send.as_ref().is_some_and(|x| x.reset_pending || (x.pending_blocked() && x.blocked_at != Some(x.max)))))
            || (self.one_rtt.is_some() && (self.local_cids.iter().any(|c| !c.announced) || !self.retire_pending.is_empty() || (self.server && self.confirmed && !self.new_tokens.is_empty())))
    }

    /// the frames of the application space: control frames, then stream data
    fn fill_app(&mut self, b: &mut Building, room: usize, one_rtt: bool) {
        let left = |b: &Building| room.saturating_sub(b.payload.len());
        macro_rules! put {
            ($f:expr, $sent:expr) => {{
                let f = $f;
                if frame::len(&f) <= left(b) {
                    frame::put(&mut b.payload, &f);
                    b.sent.push($sent);
                    b.ack_eliciting = true;
                    true
                } else {
                    false
                }
            }};
        }
        if one_rtt && self.server && self.handshake_done_pending {
            if put!(Frame::HandshakeDone, Sent::HandshakeDone) {
                self.handshake_done_pending = false;
            }
        }
        if self.max_data_pending && put!(Frame::MaxData(self.rx_max_data), Sent::MaxData) {
            self.max_data_pending = false;
        }
        for (i, bidi) in [(0usize, true), (1, false)] {
            if self.max_streams_pending[i] {
                let max = if bidi { self.local_max_bidi } else { self.local_max_uni };
                if put!(Frame::MaxStreams { bidi, max }, Sent::MaxStreams(bidi)) {
                    self.max_streams_pending[i] = false;
                }
            }
            if let Some(limit) = self.streams_blocked_pending[i] {
                if put!(Frame::StreamsBlocked { bidi, limit }, Sent::StreamsBlocked(bidi)) {
                    self.streams_blocked_pending[i] = None;
                }
            }
        }
        if let Some(l) = self.data_blocked_pending {
            if put!(Frame::DataBlocked(l), Sent::DataBlocked) {
                self.data_blocked_pending = None;
            }
        }
        // per stream: MAX_STREAM_DATA, STOP_SENDING, RESET_STREAM, STREAM_DATA_BLOCKED
        let ids: Vec<u64> = self.streams.keys().copied().filter(|id| !self.over_limit(*id)).collect();
        for id in &ids {
            let id = *id;
            let Some(s) = self.streams.get(&id) else { continue };
            let max = s.recv.as_ref().filter(|r| r.max_pending).map(|r| r.max);
            let stop = s.recv.as_ref().filter(|r| r.stop_pending).and_then(|r| r.stop);
            let reset = s.send.as_ref().filter(|x| x.reset_pending).and_then(|x| x.reset);
            // data that waits for the peer's window alone (none of it may go: a window of 0
            // too), once per limit
            let blocked = s.send.as_ref().filter(|x| x.pending_blocked() && x.blocked_at != Some(x.max)).map(|x| x.max);
            if let Some(max) = max {
                if put!(Frame::MaxStreamData { id, max }, Sent::MaxStreamData(id)) {
                    if let Some(r) = self.streams.get_mut(&id).and_then(|s| s.recv.as_mut()) {
                        r.max_pending = false;
                    }
                }
            }
            if let Some(code) = stop {
                if put!(Frame::StopSending { id, code }, Sent::StopSending(id)) {
                    if let Some(r) = self.streams.get_mut(&id).and_then(|s| s.recv.as_mut()) {
                        r.stop_pending = false;
                    }
                }
            }
            if let Some((code, final_size)) = reset {
                if put!(Frame::ResetStream { id, code, final_size }, Sent::ResetStream(id)) {
                    if let Some(x) = self.streams.get_mut(&id).and_then(|s| s.send.as_mut()) {
                        x.reset_pending = false;
                    }
                }
            }
            if let Some(limit) = blocked {
                if put!(Frame::StreamDataBlocked { id, limit }, Sent::StreamDataBlocked(id)) {
                    if let Some(x) = self.streams.get_mut(&id).and_then(|s| s.send.as_mut()) {
                        x.blocked_at = Some(limit);
                    }
                }
            }
            self.gc(id);
        }
        if one_rtt {
            for i in 0..self.local_cids.len() {
                if self.local_cids[i].announced {
                    continue;
                }
                let (seq, cid, token) = (self.local_cids[i].seq, self.local_cids[i].cid.clone(), self.local_cids[i].token);
                if put!(Frame::NewConnectionId { seq, retire_prior_to: 0, cid: &cid, token }, Sent::NewConnectionId(seq)) {
                    self.local_cids[i].announced = true;
                }
            }
            while let Some(&seq) = self.retire_pending.first() {
                if !put!(Frame::RetireConnectionId(seq), Sent::RetireConnectionId(seq)) {
                    break;
                }
                self.retire_pending.remove(0);
            }
            if self.server && self.confirmed {
                while let Some(t) = self.new_tokens.first().cloned() {
                    if !put!(Frame::NewToken(&t), Sent::NewToken(t.clone())) {
                        break;
                    }
                    self.new_tokens.remove(0);
                }
            }
        }
        // stream data, the streams in turn from where the last packet left off
        let mut ids: Vec<u64> = self.streams.iter().filter(|(id, s)| s.send.as_ref().is_some_and(|x| x.wants_send()) && !self.over_limit(**id)).map(|(id, _)| *id).collect();
        if ids.is_empty() {
            return;
        }
        let start = (self.stats.sent_packets as usize) % ids.len();
        ids.rotate_left(start);
        for id in ids {
            loop {
                let l = left(b);
                if l < 16 {
                    return;
                }
                let credit = self.tx_max_data.saturating_sub(self.tx_data);
                let Some(s) = self.streams.get_mut(&id) else { break };
                let Some(send) = s.send.as_mut() else { break };
                let Some((off, len, fin)) = send.next(l - 12, credit) else {
                    // blocked by a limit: tell the peer once per limit (marked told only when the
                    // frame went: else the next packet's control frames take it)
                    if send.pending_blocked() && send.blocked_at != Some(send.max) {
                        let limit = send.max;
                        if put!(Frame::StreamDataBlocked { id, limit }, Sent::StreamDataBlocked(id)) {
                            send.blocked_at = Some(limit);
                        }
                    } else if credit == 0 && self.data_blocked_at != Some(self.tx_max_data) {
                        // in this packet (a packet with nothing else would not go, nor a timer
                        // bring it); what does not fit goes with the next
                        let limit = self.tx_max_data;
                        self.data_blocked_at = Some(limit);
                        if !put!(Frame::DataBlocked(limit), Sent::DataBlocked) {
                            self.data_blocked_pending = Some(limit);
                        }
                    }
                    break;
                };
                let hl = frame::stream_header_len(id, off, len);
                if hl > l {
                    break;
                }
                // the FIN only with the last byte: a frame cut to nothing without it is none
                let len = len.min(l - hl);
                let fin = fin && off + len as u64 == send.written();
                if len == 0 && !fin {
                    break;
                }
                let before = send.sent_max;
                frame::put_stream_header(&mut b.payload, id, off, len, fin);
                send.data(off, len, &mut b.payload);
                send.on_sent(off, len, fin);
                let grown = send.sent_max - before;
                self.tx_data += grown;
                b.sent.push(Sent::Stream { id, offset: off, len: len as u64, fin });
                b.ack_eliciting = true;
                if len == 0 {
                    break;
                }
            }
        }
    }
}

struct FrameInfo {
    ack_eliciting: bool,
    probing_only: bool,
}
