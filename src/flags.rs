// SPDX-License-Identifier: MIT

use netlink_packet_core::{
    NLM_F_ACK, NLM_F_APPEND, NLM_F_CREATE, NLM_F_EXCL, NLM_F_REPLACE,
    NLM_F_REQUEST,
};

pub(crate) const DEFAULT_NEW_FLAGS: u16 =
    NLM_F_REQUEST | NLM_F_ACK | NLM_F_CREATE | NLM_F_EXCL;

pub(crate) fn replacement_flags(flags: u16) -> u16 {
    (flags & !(NLM_F_EXCL | NLM_F_APPEND)) | NLM_F_REPLACE
}

pub(crate) fn append_flags(flags: u16) -> u16 {
    (flags & !(NLM_F_EXCL | NLM_F_REPLACE)) | NLM_F_APPEND
}

#[cfg(test)]
mod tests {
    use netlink_packet_core::{
        NLM_F_ACK, NLM_F_APPEND, NLM_F_CREATE, NLM_F_EXCL, NLM_F_REPLACE,
        NLM_F_REQUEST,
    };

    use super::{append_flags, replacement_flags, DEFAULT_NEW_FLAGS};

    const COMMON_FLAGS: u16 = NLM_F_REQUEST | NLM_F_ACK | NLM_F_CREATE;

    #[test]
    fn default_new_flags_match_iproute2() {
        assert_eq!(DEFAULT_NEW_FLAGS, COMMON_FLAGS | NLM_F_EXCL);
    }

    #[test]
    fn replacement_flags_are_idempotent_and_exclusive() {
        let replaced = COMMON_FLAGS | NLM_F_REPLACE;

        assert_eq!(replacement_flags(DEFAULT_NEW_FLAGS), replaced);
        assert_eq!(replacement_flags(replaced), replaced);
        assert_eq!(replacement_flags(COMMON_FLAGS | NLM_F_APPEND), replaced);
        assert_eq!(replacement_flags(DEFAULT_NEW_FLAGS) & NLM_F_EXCL, 0);
        assert_eq!(replacement_flags(DEFAULT_NEW_FLAGS) & NLM_F_APPEND, 0);
    }

    #[test]
    fn append_flags_are_idempotent_and_exclusive() {
        let appended = COMMON_FLAGS | NLM_F_APPEND;

        assert_eq!(append_flags(DEFAULT_NEW_FLAGS), appended);
        assert_eq!(append_flags(appended), appended);
        assert_eq!(append_flags(COMMON_FLAGS | NLM_F_REPLACE), appended);
        assert_eq!(append_flags(DEFAULT_NEW_FLAGS) & NLM_F_EXCL, 0);
        assert_eq!(append_flags(DEFAULT_NEW_FLAGS) & NLM_F_REPLACE, 0);
    }
}
