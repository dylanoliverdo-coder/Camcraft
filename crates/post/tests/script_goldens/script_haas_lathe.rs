//! The `haas-lathe.cps` script suite (#6330): the post binary on every recorded
//! edge-case stream (`recorded/streams/*.cnc`), its program or its named
//! refusal compared with the golden in `recorded/golden/haas-lathe/`.
//!
//! Regenerate after an intentional change, then read the diff:
//! `WRITE_GOLDEN=1 cargo test -p camcraft-post --test script_goldens script_haas_lathe::`
//!
//! Gate map: covers assets/posts/haas-lathe.cps, camcraft_post::post::engine,
//! camcraft_post::post::cnc, the post binary.

use crate::recorded;

post_suite!("haas-lathe.cps");
