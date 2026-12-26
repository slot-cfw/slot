const MAGIC: &[u8; 4] = b"SLK1";

pub fn is_pair(state: &[u8]) -> bool {
    state.starts_with(MAGIC)
}

pub fn local(state: &[u8], player: u8) -> Option<Vec<u8>> {
    let mut rest = state.strip_prefix(MAGIC)?;
    let mut parts = Vec::with_capacity(2);
    for _ in 0..2 {
        let len = u32::from_le_bytes(rest.get(..4)?.try_into().ok()?) as usize;
        parts.push(rest.get(4..4 + len)?);
        rest = &rest[4 + len..];
    }
    rest.is_empty()
        .then(|| parts.get(usize::from(player)).map(|p| p.to_vec()))
        .flatten()
}

pub fn pair(state: &[u8]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    for _ in 0..2 {
        out.extend_from_slice(&(state.len() as u32).to_le_bytes());
        out.extend_from_slice(state);
    }
    out
}

fn bios(state: &[u8]) -> Option<u32> {
    let gba = if is_pair(state) {
        local(state, 0)?
    } else {
        state.to_vec()
    };
    (gba.len() >= 0x400).then(|| u32::from_le_bytes(gba[4..8].try_into().unwrap()))
}

pub fn same_bios(a: &[u8], b: &[u8]) -> bool {
    match (bios(a), bios(b)) {
        (Some(a), Some(b)) => a == b,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_state_splits_per_player_or_is_rejected_whole() {
        {
            let mut state = MAGIC.to_vec();
            for gba in [&b"zero"[..], &b"one!"[..]] {
                state.extend_from_slice(&4u32.to_le_bytes());
                state.extend_from_slice(gba);
            }
            assert_eq!(local(&state, 0).as_deref(), Some(&b"zero"[..]));
            assert_eq!(local(&state, 1).as_deref(), Some(&b"one!"[..]));
        }
        {
            let whole = pair(b"gba");
            assert_eq!(local(b"a one-GBA state", 0), None);
            assert_eq!(local(&whole[..whole.len() - 1], 0), None);
            assert_eq!(local(&[whole.as_slice(), b"x"].concat(), 0), None);
            assert_eq!(local(&whole, 2), None);
        }
    }

    fn gba(bios: u32) -> Vec<u8> {
        let mut state = vec![0u8; 0x400];
        state[4..8].copy_from_slice(&bios.to_le_bytes());
        state
    }

    #[test]
    fn bios_mismatch_is_spotted_in_single_and_paired_states() {
        {
            assert!(same_bios(&pair(&gba(0xBAAE187F)), &gba(0xBAAE187F)));
            assert!(same_bios(&gba(1), &pair(&gba(1))));
        }
        {
            assert!(!same_bios(&pair(&gba(0xBAAE187F)), &pair(&gba(0xA6473709))));
        }
    }
}
