//! #6542: the file form of where a post came from. The key is written only when
//! it differs from what a file without it reads as, so every earlier file
//! saves as it was and loads with its post kept (a post other than the
//! built-in default reads as the user's pick).
//!
//! Provenance: our own design (issue #6542); no vendor material.

use serde::{Deserialize, Serialize};

use crate::post_source::{PostRef, PostSource};

/// The file mirror of the `PostRef` singleton (M3.3): exactly the two
/// choices a document can carry beyond the default, each spelled for
/// what it is - a registry name or a path, never one string standing
/// ambiguously for both.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum PostDto {
    Named(String),
    File(String),
}

/// The document's post as the file names it (#3537: a hidden alias reads as the registry name it selects).
pub(super) fn doc_ref(post: Option<PostDto>) -> PostRef {
    match post {
        Some(PostDto::Named(name)) => crate::posting::aliases::current_ref(PostRef::Named(name)),
        Some(PostDto::File(path)) => PostRef::File(path),
        None => PostRef::Builtin,
    }
}

/// A setup's source: absent or unknown reads from its own post.
pub(super) fn setup(post: &Option<super::SetupPostDto>, word: Option<&str>) -> PostSource {
    match post {
        Some(p) => read(word, &p.to_ref()),
        None => PostSource::Default,
    }
}

/// The key to store: `None` when the source is what a reader infers.
pub(super) fn write(post: Option<&PostRef>, source: PostSource) -> Option<String> {
    let inferred = PostSource::inferred(post.unwrap_or(&PostRef::Builtin));
    (source != inferred).then(|| source.word().to_owned())
}

/// The source a file states. An absent or unknown word (a newer build's) reads as the
/// inferred source and keeps the post: an optional field never refuses a file.
pub(super) fn read(word: Option<&str>, post: &PostRef) -> PostSource {
    word.and_then(PostSource::from_word).unwrap_or_else(|| PostSource::inferred(post))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_inferred_source_writes_no_key_and_each_other_source_round_trips() {
        let haas = PostRef::Named("Haas".into());
        assert_eq!(write(Some(&PostRef::Builtin), PostSource::Default), None);
        assert_eq!(write(Some(&haas), PostSource::User), None);
        for (post, source) in [
            (PostRef::Builtin, PostSource::User),
            (haas.clone(), PostSource::Machine),
            (haas.clone(), PostSource::Default),
        ] {
            let word = write(Some(&post), source);
            assert_eq!(read(word.as_deref(), &post), source, "{post:?} {source:?}");
        }
        assert_eq!(read(Some("auto"), &haas), PostSource::User, "an unknown word reads as the inferred source");
        assert_eq!(read(Some("auto"), &PostRef::Builtin), PostSource::Default);
    }
}
