use memchr::memchr;

use super::super::Parser;
use crate::{
    data::{NodeId, Syntax, SyntaxNode, TimestampData},
    environment,
};

impl<'a, 'b, Environment: environment::Environment> Parser<'a, 'b, Environment> {
    /// Parse a timestamp from `text` and return the data + bytes consumed.
    /// Does NOT allocate an arena node — use [`try_parse_timestamp`] when a
    /// node is needed in the parse tree.
    #[inline(never)]
    pub fn parse_timestamp(&self, text: &'a str) -> Option<(TimestampData<'a>, usize)> {
        let bytes = text.as_bytes();
        if bytes.is_empty() || (bytes[0] != b'<' && bytes[0] != b'[') {
            return None;
        }

        // Links [[...]] and targets <<...>> start with the same delimiter
        // character as timestamps, so reject the double-delimiter form here.
        if bytes.len() > 1 && bytes[0] == bytes[1] {
            return None;
        }

        let closing = if bytes[0] == b'<' { b'>' } else { b']' };

        // Find closing bracket
        let mut found_close = None;
        let mut search_pos = 1;
        while search_pos < text.len() {
            match memchr(closing, &bytes[search_pos..]) {
                Some(offset) => {
                    let i = search_pos + offset;
                    if i + 1 >= text.len() || super::super::is_post_char(bytes[i + 1]) {
                        found_close = Some(i);
                        break;
                    }
                    search_pos = i + 1;
                }
                None => break,
            }
        }

        let close = found_close?;

        let raw = &text[..close + 1];
        let timestamp_data = TimestampData::new(raw)?;
        Some((timestamp_data, close + 1))
    }

    #[expect(
        clippy::missing_inline_in_public_items,
        reason = "This function is both huge, so adding `inline` to it might cause problems downstream, and on the hot path, meaning that `inline(never)` would disable inlining"
    )]
    pub fn try_parse_timestamp(
        &mut self,
        text: &'a str,
        start: usize,
    ) -> Option<(NodeId, usize)> {
        let (timestamp_data, consumed) = self.parse_timestamp(text)?;

        // Absorb trailing spaces/tabs into the timestamp's post-blank,
        // matching Emacs org-element behaviour.
        let post_blank = text[consumed..]
            .bytes()
            .take_while(|&b| b == b' ' || b == b'\t')
            .count();
        let total = consumed + post_blank;

        let node = self.arena.alloc(
            SyntaxNode::new(
                Syntax::Timestamp(self.bump.alloc(timestamp_data)),
                (start, start + total),
                self.bump,
            )
            .content((start + 1, start + consumed - 1))
            .post_blank(post_blank)
            .build(),
        );

        Some((node, total))
    }
}
