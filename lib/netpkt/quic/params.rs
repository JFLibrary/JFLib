// params -- QUIC's transport parameters (RFC 9000 7.4, 18): written and read with their checks
// (each at most once, the limits of each value, the server's alone not from a client)

use alloc::vec::Vec;

use super::{put_varint, varint_len, Rd, MAX_CID_LEN, MAX_VARINT, TRANSPORT_PARAMETER_ERROR};

const ORIGINAL_DCID: u64 = 0x00;
const MAX_IDLE_TIMEOUT: u64 = 0x01;
const STATELESS_RESET_TOKEN: u64 = 0x02;
const MAX_UDP_PAYLOAD_SIZE: u64 = 0x03;
const INITIAL_MAX_DATA: u64 = 0x04;
const INITIAL_MAX_STREAM_DATA_BIDI_LOCAL: u64 = 0x05;
const INITIAL_MAX_STREAM_DATA_BIDI_REMOTE: u64 = 0x06;
const INITIAL_MAX_STREAM_DATA_UNI: u64 = 0x07;
const INITIAL_MAX_STREAMS_BIDI: u64 = 0x08;
const INITIAL_MAX_STREAMS_UNI: u64 = 0x09;
const ACK_DELAY_EXPONENT: u64 = 0x0a;
const MAX_ACK_DELAY: u64 = 0x0b;
const DISABLE_ACTIVE_MIGRATION: u64 = 0x0c;
const PREFERRED_ADDRESS: u64 = 0x0d;
const ACTIVE_CONNECTION_ID_LIMIT: u64 = 0x0e;
const INITIAL_SCID: u64 = 0x0f;
const RETRY_SCID: u64 = 0x10;

/// a server's preferred address (RFC 9000 18.2, 9.6)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreferredAddress {
    pub v4: ([u8; 4], u16),
    pub v6: ([u8; 16], u16),
    pub cid: Vec<u8>,
    pub token: [u8; 16],
}

/// the transport parameters of one side
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Params {
    pub original_dcid: Option<Vec<u8>>,
    /// milliseconds, 0: none
    pub max_idle_timeout: u64,
    pub stateless_reset_token: Option<[u8; 16]>,
    pub max_udp_payload_size: u64,
    pub initial_max_data: u64,
    pub initial_max_stream_data_bidi_local: u64,
    pub initial_max_stream_data_bidi_remote: u64,
    pub initial_max_stream_data_uni: u64,
    pub initial_max_streams_bidi: u64,
    pub initial_max_streams_uni: u64,
    pub ack_delay_exponent: u64,
    /// milliseconds
    pub max_ack_delay: u64,
    pub disable_active_migration: bool,
    pub preferred_address: Option<PreferredAddress>,
    pub active_connection_id_limit: u64,
    pub initial_scid: Option<Vec<u8>>,
    pub retry_scid: Option<Vec<u8>>,
}

impl Default for Params {
    /// the values of parameters that are not sent (RFC 9000 18.2)
    fn default() -> Params {
        Params {
            original_dcid: None,
            max_idle_timeout: 0,
            stateless_reset_token: None,
            max_udp_payload_size: 65527,
            initial_max_data: 0,
            initial_max_stream_data_bidi_local: 0,
            initial_max_stream_data_bidi_remote: 0,
            initial_max_stream_data_uni: 0,
            initial_max_streams_bidi: 0,
            initial_max_streams_uni: 0,
            ack_delay_exponent: 3,
            max_ack_delay: 25,
            disable_active_migration: false,
            preferred_address: None,
            active_connection_id_limit: 2,
            initial_scid: None,
            retry_scid: None,
        }
    }
}

fn put_int(out: &mut Vec<u8>, id: u64, v: u64) {
    put_varint(out, id);
    put_varint(out, varint_len(v) as u64);
    put_varint(out, v);
}

fn put_bytes(out: &mut Vec<u8>, id: u64, v: &[u8]) {
    put_varint(out, id);
    put_varint(out, v.len() as u64);
    out.extend_from_slice(v);
}

/// why parameters are refused (TRANSPORT_PARAMETER_ERROR)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParamError(pub &'static str);

impl ParamError {
    pub fn code(&self) -> u64 {
        TRANSPORT_PARAMETER_ERROR
    }
}

impl Params {
    /// the parameters as the extension carries them; values that equal the defaults are left
    /// out, `grease` adds a reserved parameter (31 * N + 27, RFC 9000 18.1)
    pub fn encode(&self, grease: Option<u64>) -> Vec<u8> {
        let d = Params::default();
        let mut o = Vec::new();
        if let Some(c) = &self.original_dcid {
            put_bytes(&mut o, ORIGINAL_DCID, c);
        }
        if self.max_idle_timeout != 0 {
            put_int(&mut o, MAX_IDLE_TIMEOUT, self.max_idle_timeout);
        }
        if let Some(t) = &self.stateless_reset_token {
            put_bytes(&mut o, STATELESS_RESET_TOKEN, t);
        }
        if self.max_udp_payload_size != d.max_udp_payload_size {
            put_int(&mut o, MAX_UDP_PAYLOAD_SIZE, self.max_udp_payload_size);
        }
        for (id, v) in [
            (INITIAL_MAX_DATA, self.initial_max_data),
            (INITIAL_MAX_STREAM_DATA_BIDI_LOCAL, self.initial_max_stream_data_bidi_local),
            (INITIAL_MAX_STREAM_DATA_BIDI_REMOTE, self.initial_max_stream_data_bidi_remote),
            (INITIAL_MAX_STREAM_DATA_UNI, self.initial_max_stream_data_uni),
            (INITIAL_MAX_STREAMS_BIDI, self.initial_max_streams_bidi),
            (INITIAL_MAX_STREAMS_UNI, self.initial_max_streams_uni),
        ] {
            if v != 0 {
                put_int(&mut o, id, v);
            }
        }
        if self.ack_delay_exponent != d.ack_delay_exponent {
            put_int(&mut o, ACK_DELAY_EXPONENT, self.ack_delay_exponent);
        }
        if self.max_ack_delay != d.max_ack_delay {
            put_int(&mut o, MAX_ACK_DELAY, self.max_ack_delay);
        }
        if self.disable_active_migration {
            put_bytes(&mut o, DISABLE_ACTIVE_MIGRATION, &[]);
        }
        if let Some(p) = &self.preferred_address {
            let mut b = Vec::new();
            b.extend_from_slice(&p.v4.0);
            b.extend_from_slice(&p.v4.1.to_be_bytes());
            b.extend_from_slice(&p.v6.0);
            b.extend_from_slice(&p.v6.1.to_be_bytes());
            b.push(p.cid.len() as u8);
            b.extend_from_slice(&p.cid);
            b.extend_from_slice(&p.token);
            put_bytes(&mut o, PREFERRED_ADDRESS, &b);
        }
        if self.active_connection_id_limit != d.active_connection_id_limit {
            put_int(&mut o, ACTIVE_CONNECTION_ID_LIMIT, self.active_connection_id_limit);
        }
        if let Some(c) = &self.initial_scid {
            put_bytes(&mut o, INITIAL_SCID, c);
        }
        if let Some(c) = &self.retry_scid {
            put_bytes(&mut o, RETRY_SCID, c);
        }
        if let Some(n) = grease {
            put_bytes(&mut o, 31 * (n % (1 << 20)) + 27, &[]);
        }
        o
    }

    /// the parameters of the peer; `from_server` says which side sent them (a client must not
    /// send the server's own: original_destination_connection_id, stateless_reset_token,
    /// preferred_address, retry_source_connection_id)
    pub fn decode(b: &[u8], from_server: bool) -> Result<Params, ParamError> {
        let mut p = Params::default();
        let mut seen: Vec<u64> = Vec::new();
        let mut r = Rd::new(b);
        while !r.is_empty() {
            let id = r.varint().ok_or(ParamError("a parameter cut short"))?;
            let n = r.varint().ok_or(ParamError("a parameter cut short"))?;
            let v = r.take(usize::try_from(n).map_err(|_| ParamError("a parameter cut short"))?).ok_or(ParamError("a parameter cut short"))?;
            if id <= RETRY_SCID {
                if seen.contains(&id) {
                    return Err(ParamError("a parameter twice"));
                }
                seen.push(id);
            }
            let server_only = matches!(id, ORIGINAL_DCID | STATELESS_RESET_TOKEN | PREFERRED_ADDRESS | RETRY_SCID);
            if server_only && !from_server {
                return Err(ParamError("a server's parameter from a client"));
            }
            let int = || -> Result<u64, ParamError> {
                let mut x = Rd::new(v);
                let i = x.varint().ok_or(ParamError("an integer parameter cut short"))?;
                if !x.is_empty() {
                    return Err(ParamError("an integer parameter with more bytes"));
                }
                Ok(i)
            };
            let cid = || -> Result<Vec<u8>, ParamError> {
                if v.len() > MAX_CID_LEN {
                    return Err(ParamError("a connection ID longer than 20 bytes"));
                }
                Ok(Vec::from(v))
            };
            match id {
                ORIGINAL_DCID => p.original_dcid = Some(cid()?),
                MAX_IDLE_TIMEOUT => p.max_idle_timeout = int()?,
                STATELESS_RESET_TOKEN => {
                    let t: [u8; 16] = v.try_into().map_err(|_| ParamError("stateless_reset_token not 16 bytes"))?;
                    p.stateless_reset_token = Some(t);
                }
                MAX_UDP_PAYLOAD_SIZE => {
                    p.max_udp_payload_size = int()?;
                    if p.max_udp_payload_size < 1200 {
                        return Err(ParamError("max_udp_payload_size below 1200"));
                    }
                }
                INITIAL_MAX_DATA => p.initial_max_data = int()?,
                INITIAL_MAX_STREAM_DATA_BIDI_LOCAL => p.initial_max_stream_data_bidi_local = int()?,
                INITIAL_MAX_STREAM_DATA_BIDI_REMOTE => p.initial_max_stream_data_bidi_remote = int()?,
                INITIAL_MAX_STREAM_DATA_UNI => p.initial_max_stream_data_uni = int()?,
                INITIAL_MAX_STREAMS_BIDI | INITIAL_MAX_STREAMS_UNI => {
                    let n = int()?;
                    if n > super::frame::MAX_STREAMS {
                        return Err(ParamError("more than 2^60 streams"));
                    }
                    if id == INITIAL_MAX_STREAMS_BIDI {
                        p.initial_max_streams_bidi = n;
                    } else {
                        p.initial_max_streams_uni = n;
                    }
                }
                ACK_DELAY_EXPONENT => {
                    p.ack_delay_exponent = int()?;
                    if p.ack_delay_exponent > 20 {
                        return Err(ParamError("ack_delay_exponent above 20"));
                    }
                }
                MAX_ACK_DELAY => {
                    p.max_ack_delay = int()?;
                    if p.max_ack_delay >= 1 << 14 {
                        return Err(ParamError("max_ack_delay of 2^14 or more"));
                    }
                }
                DISABLE_ACTIVE_MIGRATION => {
                    if !v.is_empty() {
                        return Err(ParamError("disable_active_migration with a value"));
                    }
                    p.disable_active_migration = true;
                }
                PREFERRED_ADDRESS => {
                    let mut x = Rd::new(v);
                    let f = || ParamError("preferred_address cut short");
                    let ip4: [u8; 4] = x.take(4).ok_or(f())?.try_into().map_err(|_| f())?;
                    let port4 = x.u16().ok_or(f())?;
                    let ip6: [u8; 16] = x.take(16).ok_or(f())?.try_into().map_err(|_| f())?;
                    let port6 = x.u16().ok_or(f())?;
                    let n = x.u8().ok_or(f())? as usize;
                    if n == 0 || n > MAX_CID_LEN {
                        return Err(ParamError("preferred_address: a connection ID of 0 or more than 20 bytes"));
                    }
                    let c = Vec::from(x.take(n).ok_or(f())?);
                    let token: [u8; 16] = x.take(16).ok_or(f())?.try_into().map_err(|_| f())?;
                    if !x.is_empty() {
                        return Err(ParamError("preferred_address with more bytes"));
                    }
                    p.preferred_address = Some(PreferredAddress { v4: (ip4, port4), v6: (ip6, port6), cid: c, token });
                }
                ACTIVE_CONNECTION_ID_LIMIT => {
                    p.active_connection_id_limit = int()?;
                    if p.active_connection_id_limit < 2 {
                        return Err(ParamError("active_connection_id_limit below 2"));
                    }
                }
                INITIAL_SCID => p.initial_scid = Some(cid()?),
                RETRY_SCID => p.retry_scid = Some(cid()?),
                _ => {} // unknown parameters are ignored (7.4.2)
            }
        }
        for v in [p.initial_max_data, p.initial_max_stream_data_bidi_local, p.initial_max_stream_data_bidi_remote, p.initial_max_stream_data_uni] {
            if v > MAX_VARINT {
                return Err(ParamError("a limit past 2^62"));
            }
        }
        Ok(p)
    }

    /// what 0-RTT depends on (RFC 9000 7.4.1): the limits a client remembers, hashed; a server
    /// takes 0-RTT only when they are the same as when its ticket was made
    pub fn early_context(&self, app: &[u8]) -> [u8; 32] {
        let mut b = Vec::new();
        for v in [
            self.initial_max_data,
            self.initial_max_stream_data_bidi_local,
            self.initial_max_stream_data_bidi_remote,
            self.initial_max_stream_data_uni,
            self.initial_max_streams_bidi,
            self.initial_max_streams_uni,
            self.active_connection_id_limit,
            self.max_udp_payload_size,
            self.disable_active_migration as u64,
        ] {
            b.extend_from_slice(&v.to_be_bytes());
        }
        b.extend_from_slice(app);
        ::crypto::sha256(&b)
    }
}
