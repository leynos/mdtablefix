//! Proves the separator grammar preserves alignment tags and shape.
//!
//! The lemmas characterize `model::separator`, including its three-character
//! minimum, so `delimiter_lemmas` can prove that parsing the delimiter row
//! recovers the table's per-column alignments.
use vstd::prelude::*;

use super::{
    Align,
    model::{alignment, separator},
};
verus! {

/// Proves that formatting any alignment at width w parses back to that tag.
///
/// There are no input preconditions. The separator model raises widths below
/// three to the Markdown minimum before placing alignment colons.
pub proof fn lemma_separator_alignment(a: Align, w: nat)
    ensures
        alignment(separator(a, w)) == Some(a),
{
    let n = if w < 3 {
        3
    } else {
        w
    };
    assert(n >= 3);
    match a {
        Align::None => {
            assert(separator(a, w) == super::model::dashes(n));
            assert(separator(a, w).len() == n);
            assert forall|i: int| 0 <= i < separator(a, w).len() implies separator(a, w)[i]
                == '-' by {
                assert(super::model::dashes(n)[i] == '-');
            }
            assert(alignment(separator(a, w)) == Some(Align::None));
        },
        Align::Left => {
            assert(separator(a, w) == seq![':'] + super::model::dashes((n - 1) as nat));
            assert(separator(a, w).len() == n);
            assert(separator(a, w)[0] == ':');
            assert(separator(a, w).last() == '-');
            assert forall|i: int| 1 <= i < separator(a, w).len() implies separator(a, w)[i]
                == '-' by {
                assert(super::model::dashes((n - 1) as nat)[i - 1] == '-');
            }
            assert(alignment(separator(a, w)) == Some(Align::Left));
        },
        Align::Right => {
            assert(separator(a, w) == super::model::dashes((n - 1) as nat) + seq![':']);
            assert(separator(a, w).len() == n);
            assert(separator(a, w).last() == ':');
            assert forall|i: int| 0 <= i < separator(a, w).len() - 1 implies separator(a, w)[i]
                == '-' by {
                assert(super::model::dashes((n - 1) as nat)[i] == '-');
            }
            assert(alignment(separator(a, w)) == Some(Align::Right));
        },
        Align::Center => {
            assert(separator(a, w) == seq![':'] + super::model::dashes((n - 2) as nat) + seq![':']);
            assert(separator(a, w).len() == n);
            assert(separator(a, w)[0] == ':');
            assert(separator(a, w).last() == ':');
            assert forall|i: int| 1 <= i < separator(a, w).len() - 1 implies separator(a, w)[i]
                == '-' by {
                assert(super::model::dashes((n - 2) as nat)[i - 1] == '-');
            }
            assert(alignment(separator(a, w)) == Some(Align::Center));
        },
    }
}

/// Proves separator width, alphabet, and trimming properties.
///
/// There are no input preconditions. The result is at least three characters,
/// contains only hyphens and alignment colons, has no table boundary or layout
/// characters, and is unchanged by ASCII-space trimming.
pub proof fn lemma_separator_shape(a: Align, w: nat)
    ensures
        separator(a, w).len() >= 3,
        forall|i: int|
            0 <= i < separator(a, w).len() ==> separator(a, w)[i] == '-' || separator(a, w)[i]
                == ':',
        forall|i: int|
            0 <= i < separator(a, w).len() ==> separator(a, w)[i] != '|' && separator(a, w)[i]
                != '\\' && separator(a, w)[i] != ' ',
        super::text_spec::trim(separator(a, w)) == separator(a, w),
{
    let n = if w < 3 {
        3
    } else {
        w
    };
    assert(n >= 3);
    match a {
        Align::None => {
            assert(separator(a, w) == super::model::dashes(n));
            assert(separator(a, w).len() == n);
            assert forall|i: int| 0 <= i < n implies separator(a, w)[i] == '-' by {
                assert(super::model::dashes(n)[i] == '-');
            }
        },
        Align::Left => {
            assert(separator(a, w) == seq![':'] + super::model::dashes((n - 1) as nat));
            assert(separator(a, w).len() == n);
            assert forall|i: int| 0 <= i < n implies separator(a, w)[i] == '-' || separator(a, w)[i]
                == ':' by {
                if i == 0 {
                    assert(separator(a, w)[i] == ':');
                } else {
                    assert(super::model::dashes((n - 1) as nat)[i - 1] == '-');
                }
            }
        },
        Align::Right => {
            assert(separator(a, w) == super::model::dashes((n - 1) as nat) + seq![':']);
            assert(separator(a, w).len() == n);
            assert forall|i: int| 0 <= i < n implies separator(a, w)[i] == '-' || separator(a, w)[i]
                == ':' by {
                if i == n - 1 {
                    assert(separator(a, w)[i] == ':');
                } else {
                    assert(super::model::dashes((n - 1) as nat)[i] == '-');
                }
            }
        },
        Align::Center => {
            assert(separator(a, w) == seq![':'] + super::model::dashes((n - 2) as nat) + seq![':']);
            assert(separator(a, w).len() == n);
            assert forall|i: int| 0 <= i < n implies separator(a, w)[i] == '-' || separator(a, w)[i]
                == ':' by {
                if i == 0 || i == n - 1 {
                    assert(separator(a, w)[i] == ':');
                } else {
                    assert(super::model::dashes((n - 2) as nat)[i - 1] == '-');
                }
            }
        },
    }
    match a {
        Align::None => {
            assert forall|i: int| 0 <= i < separator(a, w).len() implies separator(a, w)[i] != '|'
                && separator(a, w)[i] != '\\' && separator(a, w)[i] != ' ' by {
                assert(super::model::dashes(n)[i] == '-');
            }
        },
        Align::Left => {
            assert forall|i: int| 0 <= i < separator(a, w).len() implies separator(a, w)[i] != '|'
                && separator(a, w)[i] != '\\' && separator(a, w)[i] != ' ' by {
                if i == 0 {
                    assert(separator(a, w)[i] == ':');
                } else {
                    assert(super::model::dashes((n - 1) as nat)[i - 1] == '-');
                }
            }
        },
        Align::Right => {
            assert forall|i: int| 0 <= i < separator(a, w).len() implies separator(a, w)[i] != '|'
                && separator(a, w)[i] != '\\' && separator(a, w)[i] != ' ' by {
                if i == n - 1 {
                    assert(separator(a, w)[i] == ':');
                } else {
                    assert(super::model::dashes((n - 1) as nat)[i] == '-');
                }
            }
        },
        Align::Center => {
            assert forall|i: int| 0 <= i < separator(a, w).len() implies separator(a, w)[i] != '|'
                && separator(a, w)[i] != '\\' && separator(a, w)[i] != ' ' by {
                if i == 0 || i == n - 1 {
                    assert(separator(a, w)[i] == ':');
                } else {
                    assert(super::model::dashes((n - 2) as nat)[i - 1] == '-');
                }
            }
        },
    }
    assert(super::text_spec::trim(separator(a, w)) == separator(a, w));
}

} // verus!
