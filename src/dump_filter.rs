// SPDX-License-Identifier: MIT

use std::{
    pin::Pin,
    task::{Context, Poll},
};

use futures_util::Stream;

pub(crate) struct FilterDump<S, F> {
    inner: S,
    filter: F,
}

impl<S, F> FilterDump<S, F> {
    pub(crate) fn new(inner: S, filter: F) -> Self {
        Self { inner, filter }
    }
}

impl<S, T, E, F> Stream for FilterDump<S, F>
where
    S: Stream<Item = Result<T, E>>,
    F: FnMut(&T) -> Result<bool, E>,
{
    type Item = Result<T, E>;

    fn poll_next(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Self::Item>> {
        // SAFETY: `inner` is structurally pinned in `FilterDump`. It is never
        // moved after the outer stream is pinned. `filter` is not pinned, so
        // mutably borrowing it does not move the inner stream.
        let this = unsafe { self.get_unchecked_mut() };
        loop {
            match unsafe { Pin::new_unchecked(&mut this.inner) }.poll_next(cx) {
                Poll::Ready(Some(Ok(item))) => match (this.filter)(&item) {
                    Ok(true) => return Poll::Ready(Some(Ok(item))),
                    Ok(false) => {}
                    Err(err) => return Poll::Ready(Some(Err(err))),
                },
                other => return other,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use futures_util::stream::{self, StreamExt};

    use super::FilterDump;

    #[tokio::test]
    async fn filters_matching_items_and_preserves_errors() {
        let source = stream::iter([
            Ok::<u32, &str>(1),
            Ok(2),
            Err("connection error"),
            Ok(3),
            Ok(4),
        ]);
        let filtered = FilterDump::new(source, |value: &u32| {
            Ok::<bool, &str>(value % 2 == 0)
        });

        assert_eq!(
            filtered.collect::<Vec<_>>().await,
            vec![Ok(2), Err("connection error"), Ok(4)]
        );
    }

    #[tokio::test]
    async fn yields_filter_errors() {
        let source = stream::iter([Ok::<u32, &str>(1), Ok(2)]);
        let filtered = FilterDump::new(source, |value: &u32| {
            if *value == 2 {
                Err("cannot decide")
            } else {
                Ok(true)
            }
        });

        assert_eq!(
            filtered.collect::<Vec<_>>().await,
            vec![Ok(1), Err("cannot decide")]
        );
    }
}
