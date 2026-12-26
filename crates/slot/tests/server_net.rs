use slot::server::{announcement, answer, claims, conflicts, heard, probe, respond, Heard};
use std::net::SocketAddr;
use std::net::{Ipv4Addr, SocketAddrV4};

const IP: Ipv4Addr = Ipv4Addr::new(192, 168, 4, 77);

fn query_type(labels: &[&str], qtype: u8) -> Vec<u8> {
    let mut q = query(labels);
    let n = q.len();
    q[n - 3] = qtype;
    q
}

fn query(labels: &[&str]) -> Vec<u8> {
    let mut q = vec![0x12, 0x34, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for l in labels {
        q.push(l.len() as u8);
        q.extend_from_slice(l.as_bytes());
    }
    q.extend_from_slice(&[0, 0, 1, 0, 1]);
    q
}

const HOST: &str = "slot";
const NAME: [u8; 12] = *b"\x04slot\x05local\x00";

fn expected_a(id: [u8; 2], question: bool, class: [u8; 2], ttl: u8) -> Vec<u8> {
    let mut v = id.to_vec();
    v.extend_from_slice(&[0x84, 0, 0, question as u8, 0, 1, 0, 0, 0, 0]);
    if question {
        v.extend_from_slice(&NAME);
        v.extend_from_slice(&[0, 1, 0, 1]);
    }
    v.extend_from_slice(&NAME);
    v.extend_from_slice(&[0, 1]);
    v.extend_from_slice(&class);
    v.extend_from_slice(&[0, 0, 0, ttl, 0, 4, 192, 168, 4, 77]);
    v
}

fn src(port: u16) -> SocketAddrV4 {
    SocketAddrV4::new(Ipv4Addr::new(192, 168, 4, 20), port)
}

#[test]
fn a_query_for_the_name_gets_the_right_record_and_destination() {
    {
        let reply = answer(&query(&["slot", "local"]), IP, HOST).unwrap();
        assert_eq!(reply, expected_a([0, 0], false, [0x80, 1], 120));
    }
    {
        let (reply, to) = respond(&query(&["slot", "local"]), IP, HOST, src(49152)).unwrap();
        assert_eq!(to, src(49152));
        assert_eq!(reply, expected_a([0x12, 0x34], true, [0, 1], 10));
    }
    {
        let (reply, to) = respond(&query(&["slot", "local"]), IP, HOST, src(5353)).unwrap();
        assert_eq!(to, SocketAddrV4::new(Ipv4Addr::new(224, 0, 0, 251), 5353));
        assert_eq!(reply, expected_a([0, 0], false, [0x80, 1], 120));
    }
    {
        let reply = answer(&query_type(&["slot", "local"], 28), IP, HOST).unwrap();
        let mut want = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0];
        want.extend_from_slice(&NAME);
        want.extend_from_slice(&[0, 47, 0x80, 1, 0, 0, 0, 120, 0, 15]);
        want.extend_from_slice(&NAME);
        want.extend_from_slice(&[0, 1, 0x40]);
        assert_eq!(reply, want);
    }
    {
        assert!(answer(&query(&["SLOT", "Local"]), IP, HOST).is_some());
    }
    {
        let mut p = vec![0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
        p.extend_from_slice(&[
            4, b's', b'l', b'o', b't', 0xc0, 23, 0, 1, 0, 1, 5, b'l', b'o', b'c', b'a', b'l', 0,
        ]);
        assert!(answer(&p, IP, HOST).is_some());
    }
    {
        for host in ["slot", "slot-2"] {
            let reply = answer(&query_type(&[host, "local"], 28), IP, host).unwrap();
            let encoded = host.len() + 1 + 6 + 1;
            let rdlength =
                u16::from_be_bytes([reply[12 + encoded + 8], reply[12 + encoded + 9]]) as usize;
            assert_eq!(rdlength, reply.len() - (12 + encoded + 10), "{host}");
            assert_eq!(rdlength, encoded + 3, "{host}");
        }
    }
}

#[test]
fn ignores_malformed_packets() {
    let q = query(&["slot", "local"]);
    for n in 0..q.len() {
        assert!(answer(&q[..n], IP, HOST).is_none(), "truncated at {n}");
    }
    let mut p = vec![0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    p.extend_from_slice(&[0xc0, 12, 0, 1, 0, 1]);
    assert!(answer(&p, IP, HOST).is_none());
    let mut p = vec![0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    p.extend_from_slice(&[1, b'a', 0xc0, 12, 0, 1, 0, 1]);
    assert!(answer(&p, IP, HOST).is_none());
    let mut p = vec![0, 1, 0, 0, 0xff, 0xff, 0, 0, 0, 0, 0, 0];
    p.extend_from_slice(&[0xff; 64]);
    assert!(answer(&p, IP, HOST).is_none());
}

const OTHER: Ipv4Addr = Ipv4Addr::new(192, 168, 4, 20);

fn from(ip: Ipv4Addr) -> SocketAddr {
    SocketAddr::V4(SocketAddrV4::new(ip, 5353))
}

#[test]
fn two_devices_never_keep_the_same_name() {
    {
        let theirs = announcement("slot", OTHER, 120);
        let mut moved = theirs.clone();
        moved[6..12].copy_from_slice(&[0, 0, 0, 0, 0, 1]);
        assert!(conflicts(&moved, from(OTHER), IP, "slot"));
        assert_eq!(heard(&moved, from(OTHER), IP, "slot"), Heard::Taken);
        assert_eq!(claims(&moved, "slot"), Some(true));
    }
    {
        let reply = answer(&probe("slot", OTHER), OTHER, "slot").unwrap();
        assert_eq!(heard(&reply, from(IP), IP, "slot"), Heard::Nothing);
        assert_eq!(heard(&reply, from(OTHER), IP, "slot"), Heard::Taken);
        assert_eq!(heard(&reply, from(OTHER), IP, "slot-2"), Heard::Nothing);
    }
    {
        let higher = Ipv4Addr::new(192, 168, 4, 200);
        assert_eq!(
            heard(&probe("slot", higher), from(higher), IP, "slot"),
            Heard::Lost
        );
        assert_eq!(
            heard(&probe("slot", OTHER), from(OTHER), IP, "slot"),
            Heard::Nothing
        );
        assert_eq!(
            heard(&probe("slot-2", higher), from(higher), IP, "slot"),
            Heard::Nothing
        );
        assert_eq!(
            heard(&probe("slot", IP), from(IP), IP, "slot"),
            Heard::Nothing
        );
    }
    {
        let theirs = announcement("slot", OTHER, 120);
        assert!(conflicts(&theirs, from(OTHER), IP, "slot"));
        assert!(!conflicts(&theirs, from(OTHER), IP, "slot-2"));
        assert!(!conflicts(
            &announcement("slot", IP, 120),
            from(OTHER),
            IP,
            "slot"
        ));
        assert!(!conflicts(&probe("slot", OTHER), from(OTHER), IP, "slot"));
        assert!(!conflicts(&theirs, from(IP), IP, "slot"));
    }
}
