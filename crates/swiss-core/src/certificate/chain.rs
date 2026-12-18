//! Putting certificates in order from root to end certificate.

/// One certificate's place in the chain list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    /// Index into [`Opened::certificates`](super::Opened::certificates).
    pub index: usize,
    pub self_signed: bool,
    /// Part of the chain, rather than a leftover listed after it.
    pub in_chain: bool,
}

/// The certificates from root to end certificate, then any that do not fit, in source order.
pub fn chain(certificates: &[Vec<u8>]) -> Vec<Link> {
    let names: Vec<Option<(Vec<u8>, Vec<u8>)>> = certificates
        .iter()
        .map(|der| {
            x509_parser::parse_x509_certificate(der)
                .ok()
                .map(|(_, c)| (c.subject().as_raw().to_vec(), c.issuer().as_raw().to_vec()))
        })
        .collect();
    let self_signed = |i: usize| names[i].as_ref().is_some_and(|(s, iss)| s == iss);
    let issues = |a: usize, b: usize| {
        a != b && matches!((&names[a], &names[b]), (Some((sa, _)), Some((_, ib))) if sa == ib)
    };
    let n = certificates.len();
    // The end certificate issues no other; the first in source order when there are several.
    let end = (0..n)
        .find(|&i| names[i].is_some() && !(0..n).any(|j| issues(i, j)))
        .unwrap_or(0);
    let mut path = vec![end];
    let mut current = end;
    while !self_signed(current) {
        match (0..n).find(|&j| !path.contains(&j) && issues(j, current)) {
            Some(next) => {
                path.push(next);
                current = next;
            }
            None => break,
        }
    }
    path.reverse();
    let mut out: Vec<Link> = path
        .iter()
        .map(|&i| Link {
            index: i,
            self_signed: self_signed(i),
            in_chain: true,
        })
        .collect();
    out.extend((0..n).filter(|i| !path.contains(i)).map(|i| Link {
        index: i,
        self_signed: self_signed(i),
        in_chain: false,
    }));
    out
}

/// The position in a [`chain`] list of the end certificate, selected when a source opens.
pub fn end_position(links: &[Link]) -> usize {
    links.iter().rposition(|l| l.in_chain).unwrap_or(0)
}
