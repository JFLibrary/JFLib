// netfsx -- the program side of tools/netfs_interop.py
//
//   --s3-serve PORT      s3srv on 127.0.0.1:PORT (0: a free one), "port N" on stdout, until
//                        killed: curl --aws-sigv4 signs against it, the server checks each
//                        signature with netfs::sigv4 (bucket "test", key s3srv::ACCESS / SECRET)
//   --netfs-against s3 --endpoint URL --bucket B --access-key A --secret-key S [--region R]
//                  [--prefix P]
//                        netfs::s3::Bucket and cas's S3Store against another server (MinIO,
//                        rclone serve s3, ...), below P/<random>/: objects of any key, ranges,
//                        HEAD, DELETE, listings in pages of 2 and with a delimiter; a
//                        repository's whole life (cast::store); the lock (a second holder kept
//                        out, a lock object removed behind the holder's back: InUse).  What it
//                        wrote is removed at the end.  Exit code 1 when a check fails.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use cas::remote::S3Store;
use cas::store::{Kind, Store};
use cas::CasError;
use netfs::s3::{Bucket, Config};
use netfs::sigv4::Credentials;
use netio::client::Client;
use netio::url::Url;

use crate::s3srv::S3Srv;
use crate::T;

pub fn serve(port: u16) -> i32 {
    let Some(s) = S3Srv::start_on(port) else {
        plat::write_stdout(b"s3srv: cannot listen\n");
        return 1;
    };
    plat::write_stdout(format!("port {}\n", s.port).as_bytes());
    loop {
        plat::sleep_ms(1000);
    }
}

pub fn against(kind: &str) -> i32 {
    match kind {
        "s3" => s3(),
        _ => {
            plat::write_stdout(format!("--netfs-against: unknown kind {:?} (s3)\n", kind).as_bytes());
            2
        }
    }
}

fn arg(name: &str) -> Option<String> {
    plat::arg_value(name).map(String::from)
}

fn s3() -> i32 {
    let (Some(endpoint), Some(bucket), Some(ak), Some(sk)) = (arg("--endpoint").and_then(|e| Url::parse(&e)), arg("--bucket"), arg("--access-key"), arg("--secret-key")) else {
        plat::write_stdout(b"--netfs-against s3 needs --endpoint URL --bucket B --access-key A --secret-key S\n");
        return 2;
    };
    let region = arg("--region").unwrap_or_else(|| String::from("us-east-1"));
    let run = format!("{}/{}", arg("--prefix").unwrap_or_else(|| String::from("netfs-interop")).trim_matches('/'), crypto::hex(&plat::random_bytes::<4>()));
    let mk = || {
        let mut c = Client::new();
        c.timeout_ms = 30_000;
        Bucket::new(Config::path_style(endpoint.clone(), &region, &bucket, Credentials::new(&ak, &sk)), c)
    };
    let mut t = T { group: "interop", ok: 0, failed: 0 };
    let b = mk();
    let data = crate::cast::Rng(77).bytes(1 << 20);
    let k = |s: &str| format!("{}/{}", run, s);
    t.check("s3: put 1 MiB", b.put(&k("obj.bin"), &data).is_ok());
    t.check("s3: get", b.get(&k("obj.bin")).ok().flatten().as_deref() == Some(&data[..]));
    t.check("s3: a range", b.get_range(&k("obj.bin"), 4096, 1000).ok().as_deref() == Some(&data[4096..5096]));
    t.check("s3: a range past the end", b.get_range(&k("obj.bin"), (1 << 20) - 10, 100).ok().as_deref() == Some(&data[(1 << 20) - 10..]));
    t.check("s3: head", b.head(&k("obj.bin")).is_ok_and(|o| o.is_some_and(|o| o.size == 1 << 20)));
    // (the server checks signatures: else nothing here says the signing is right)
    let mut c = Client::new();
    c.timeout_ms = 30_000;
    let wrong = Bucket::new(Config::path_style(endpoint.clone(), &region, &bucket, Credentials::new(&ak, &format!("{}x", sk))), c);
    let r = wrong.get(&k("obj.bin"));
    t.check(&format!("s3: a wrong secret is refused ({:?})", r.as_ref().err()), matches!(r, Err(netfs::Error::Denied(_))));
    t.check("s3: get of a key that is not there", b.get(&k("none")) == Ok(None));
    t.check("s3: head of a key that is not there", b.head(&k("none")) == Ok(None));
    let odd = k("b c+d%20€ ü/x.bin");
    t.check("s3: a key of any letter", b.put(&odd, b"odd").is_ok() && b.get(&odd).ok().flatten().as_deref() == Some(&b"odd"[..]));
    t.check("s3: ... listed as it is", b.list(&k("b c"), None).is_ok_and(|l| l.objects.iter().any(|o| o.key == odd)));
    t.check("s3: an empty object", b.put(&k("empty"), b"").is_ok() && b.get(&k("empty")) == Ok(Some(Vec::new())));
    t.check("s3: delete", b.delete(&k("empty")).is_ok() && b.get(&k("empty")) == Ok(None));
    t.check("s3: delete of a key that is not there", b.delete(&k("empty")).is_ok());
    for i in 0..7 {
        let _ = b.put(&k(&format!("l/k{}", i)), b"x");
    }
    for d in ["l/d1/a", "l/d1/b", "l/d2/c"] {
        let _ = b.put(&k(d), b"yy");
    }
    let paged = mk().with_page(2);
    let l = paged.list(&k("l/"), None);
    t.check(&format!("s3: a listing in pages of 2 ({:?})", l.as_ref().map(|l| l.objects.len())), l.as_ref().is_ok_and(|l| l.objects.len() == 10));
    let l = paged.list(&k("l/"), Some("/"));
    t.check(&format!("s3: with a delimiter ({:?})", l.as_ref().map(|l| (l.objects.len(), l.prefixes.clone()))), l.as_ref().is_ok_and(|l| l.objects.len() == 7 && l.prefixes == [k("l/d1/"), k("l/d2/")]));
    t.check("s3: the server's clock", l.as_ref().is_ok_and(|l| l.server_time.is_some_and(|s| (s - plat::unix_time_ns() / 1_000_000_000).abs() < 300)));
    // a repository's whole life in an S3Store on this server
    let repo = k("repo");
    crate::cast::store(&mut t, "s3 store", &|| Box::new(S3Store::new(mk(), &repo)));
    // the lock
    let lp = k("lock");
    let a = S3Store::new(mk(), &lp).with_lock_times(crate::casremt::short());
    let g = a.lock();
    let locks = b.list(&format!("{}/locks/", lp), None).map(|l| l.objects.into_iter().map(|o| o.key).collect::<Vec<_>>()).unwrap_or_default();
    t.check(&format!("lock: taken, one lock object ({})", locks.len()), g.is_ok() && locks.len() == 1);
    t.check("lock: a second holder is kept out", matches!(S3Store::new(mk(), &lp).lock(), Err(CasError::InUse)));
    for key in &locks {
        let _ = b.delete(key);
    }
    plat::sleep_ms(1000);
    t.check("lock: removed behind the holder's back: InUse", matches!(a.put(Kind::Snapshot, "x", b"x"), Err(CasError::InUse)));
    drop(g);
    t.check("lock: the next holder takes it", S3Store::new(mk(), &lp).lock().is_ok());
    // what this run wrote goes
    let left = b.list(&format!("{}/", run), None).map(|l| l.objects).unwrap_or_default();
    for o in &left {
        let _ = b.delete(&o.key);
    }
    t.check("clean up", b.list(&format!("{}/", run), None).is_ok_and(|l| l.objects.is_empty()));
    plat::write_stdout(format!("interop s3 {}: {} ok, {} failed\n", endpoint, t.ok, t.failed).as_bytes());
    if t.failed == 0 { 0 } else { 1 }
}
