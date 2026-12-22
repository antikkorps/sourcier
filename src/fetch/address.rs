use std::net::IpAddr;

// Conservative exclusions include reachable exceptions within special blocks.
const BLOCKS: &[([u8; 4], u32)] = &[
    ([0, 0, 0, 0], 8),       // This network, RFC 791
    ([10, 0, 0, 0], 8),      // Private, RFC 1918
    ([100, 64, 0, 0], 10),   // Shared, RFC 6598
    ([127, 0, 0, 0], 8),     // Loopback, RFC 1122
    ([169, 254, 0, 0], 16),  // Link-local, RFC 3927
    ([172, 16, 0, 0], 12),   // Private, RFC 1918
    ([192, 0, 0, 0], 24),    // Protocol assignments, RFC 6890
    ([192, 0, 2, 0], 24),    // Documentation, RFC 5737
    ([192, 88, 99, 0], 24),  // Deprecated relay, RFC 7526
    ([192, 168, 0, 0], 16),  // Private, RFC 1918
    ([198, 18, 0, 0], 15),   // Benchmark, RFC 2544
    ([198, 51, 100, 0], 24), // Documentation, RFC 5737
    ([203, 0, 113, 0], 24),  // Documentation, RFC 5737
    ([224, 0, 0, 0], 4),     // Multicast, IANA IPv4 address space
    ([240, 0, 0, 0], 4),     // Reserved and broadcast, RFC 1112 and 919
];
fn public4(ip: u32) -> bool {
    !BLOCKS
        .iter()
        .any(|&(base, bits)| (ip ^ u32::from_be_bytes(base)).leading_zeros() >= bits)
}
pub(super) fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => public4(v.to_bits()),
        IpAddr::V6(v) => match v.segments() {
            // Mapped (RFC 4291) and well-known NAT64 (RFC 6052).
            [0, 0, 0, 0, 0, 0xffff, _, _] | [0x64, 0xff9b, 0, 0, 0, 0, _, _] => {
                public4(v.to_bits() as u32)
            }
            [0x2002, ..] => public4((v.to_bits() >> 80) as u32), // 6to4, RFC 3056
            [0x2001, 0..=0x1ff, ..] => false,                    // IETF assignments, RFC 2928
            [0x2001, 0xdb8, ..] => false,                        // Documentation, RFC 3849
            [0x3fff, 0..=0xfff, ..] => false,                    // Documentation, RFC 9637
            // IANA IPv6 address space: only global unicast 2000::/3.
            // This also excludes local translation 64:ff9b:1::/48 (RFC 8215).
            [first, ..] => first >> 13 == 1,
        },
    }
}
