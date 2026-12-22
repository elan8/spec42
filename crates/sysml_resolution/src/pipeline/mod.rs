//! The phase order, made explicit: parse -> lower -> freeze -> resolve.

use std::sync::Arc;
use std::time::Instant;

use source_identity::{ContentDigest, SourceLanguage, SourceRole};
use sysml_contract::StandardLibraryAvailability;
use sysml_v2_parser::{ParseError, ParsedDocument};

use crate::evaluation::EvaluationPolicy;
use crate::lower::document::LoweredDocument;
use crate::lower::memo::LoweringMemo;
use crate::lower::SemanticModelBuilder;
use crate::model::resolver;
use crate::model::DocumentIdx;
use crate::pipeline::schedule::{source_admission_rank, BuildPhaseDurations, BuildSchedule};
use crate::resolve::library_seed::SettledLibrary;

pub(crate) mod phase;
pub(crate) mod schedule;

#[derive(Clone, Copy, Default)]
pub(crate) struct BuildControls<'a> {
    pub(crate) lowering_memo: Option<&'a LoweringMemo>,
    /// Empty `lowering_memo` once this build has spliced its documents.
    pub(crate) release_lowering: bool,
    pub(crate) cancellation: Option<&'a crate::publication::BuildCancellation>,
}

impl BuildControls<'_> {
    pub(crate) fn checkpoint(
        &self,
        phase: crate::ConstructionPhase,
    ) -> Result<(), crate::BuildFailure> {
        self.cancellation
            .map_or(Ok(()), |control| control.checkpoint(phase))
    }
}

#[derive(Debug, Clone)]
pub(crate) struct OwnedSourceRecord {
    pub(crate) identity: Box<str>,
    pub(crate) role: SourceRole,
    pub(crate) language: SourceLanguage,
    pub(crate) digest: ContentDigest,
    pub(crate) payload: crate::SourcePayload,
    pub(crate) syntax: Option<Arc<crate::syntax::SyntaxAuthority>>,
}

pub(crate) type CoordinatorError = crate::BuildFailure;

/// A library that has already been parsed and solved, ready to be reused by later publications.
///
/// Holds the parsed documents rather than their text, so a workspace build pays neither the
/// library's parse nor its solve. Lowering still runs: it is per-document and cheap, and rerunning
/// it keeps every dense identity assigned by exactly the same code path as an unseeded build.
#[derive(Debug)]
pub(crate) struct PreparedLibrary {
    pub(crate) documents: Vec<PreparedDocument>,
    pub(crate) settled: SettledLibrary,
}

#[derive(Debug)]
pub(crate) struct PreparedDocument {
    pub(crate) identity: Box<str>,
    pub(crate) role: SourceRole,
    pub(crate) language: SourceLanguage,
    pub(crate) digest: ContentDigest,
    pub(crate) parsed: Arc<ParsedDocument>,
    pub(crate) parse_errors: Vec<ParseError>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SemanticModelBuildCoordinator;

impl SemanticModelBuildCoordinator {
    pub(crate) fn build_measured_with_library(
        mut sources: Vec<OwnedSourceRecord>,
        schedule: BuildSchedule,
        policy: EvaluationPolicy,
        standard_library_availability: StandardLibraryAvailability,
        library: Option<&PreparedLibrary>,
        reported: &[Box<str>],
        controls: BuildControls<'_>,
    ) -> Result<
        (
            resolver::ResolvedSemanticModel,
            crate::lower::storage::ParsedSources,
            BuildPhaseDurations,
        ),
        CoordinatorError,
    > {
        controls.checkpoint(crate::ConstructionPhase::SourceAdmission)?;
        let memo = controls.lowering_memo;
        // Library sources are ordered ahead of workspace sources so that the dense declaration
        // domain assigns them a contiguous prefix. Rendered output is sorted independently by
        // document identity, so this affects storage order only. Duplicate detection therefore
        // compares identities across the whole set, not within one role.
        sources.sort_unstable_by(|left, right| {
            source_admission_rank(left.role)
                .cmp(&source_admission_rank(right.role))
                .then_with(|| left.identity.cmp(&right.identity))
        });
        let mut identities = sources
            .iter()
            .map(|source| source.identity.as_ref())
            .chain(
                library
                    .into_iter()
                    .flat_map(|library| library.documents.iter())
                    .map(|document| document.identity.as_ref()),
            )
            .collect::<Vec<_>>();
        identities.sort_unstable();
        if identities.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(CoordinatorError::DuplicateSourceIdentity);
        }

        let parse_source = |source| {
            controls.checkpoint(crate::ConstructionPhase::SourceAdmission)?;
            Self::parse_source(source)
        };
        let parse_started = Instant::now();
        let parsed: Vec<(AdmittedSource, bool)> = match schedule {
            BuildSchedule::Sequential => sources
                .into_iter()
                .map(parse_source)
                .collect::<Result<Vec<_>, _>>()?,
            BuildSchedule::Parallel => {
                use rayon::prelude::*;
                sources
                    .into_par_iter()
                    .map(parse_source)
                    .collect::<Result<Vec<_>, _>>()?
            }
        };
        let parse = parse_started.elapsed();
        // A typed fact, not a timer: how many sources this build had to parse itself.
        let sources_parsed = parsed
            .iter()
            .filter(|(_, parsed_here)| *parsed_here)
            .count();
        let parsed: Vec<AdmittedSource> = parsed.into_iter().map(|(source, _)| source).collect();

        controls.checkpoint(crate::ConstructionPhase::Lowering)?;
        let lowering_started = Instant::now();
        let mut builder = SemanticModelBuilder::default();
        let mut documents = Vec::with_capacity(parsed.len());
        // The prepared library is admitted first and in its own recorded order, so its
        // declarations and references land on exactly the dense prefix its settled outcomes were
        // recorded against.
        for document in library.into_iter().flat_map(|library| &library.documents) {
            let admitted = builder
                .admit_document(
                    document.identity.clone(),
                    document.role,
                    document.language,
                    document.digest,
                    Arc::clone(&document.parsed),
                    document.parse_errors.clone(),
                )
                .map_err(|_| CoordinatorError::DuplicateSourceIdentity)?;
            documents.push((
                admitted,
                document.language,
                document.digest,
                Arc::clone(&document.parsed),
            ));
        }
        for (identity, role, language, digest, tree, errors) in parsed {
            let admitted = builder
                .admit_document(identity, role, language, digest, Arc::clone(&tree), errors)
                .map_err(|_| CoordinatorError::DuplicateSourceIdentity)?;
            documents.push((admitted, language, digest, tree));
        }
        // Each document is lowered on its own, in a document-local identity space, and only then
        // relocated into this build's arenas in admission order. The isolation is what makes the
        // product a value the memo can key by content digest; the ordered splice is what keeps
        // every dense identity exactly where an undivided lowering would have put it.
        let generation = memo.map(LoweringMemo::begin);
        let document_identities: Vec<_> = builder
            .documents
            .iter()
            .map(|document| document.identity.as_ref())
            .collect();
        let products = lower_documents(
            &documents,
            &document_identities,
            memo,
            generation,
            schedule,
            controls,
        )?;
        controls.checkpoint(crate::ConstructionPhase::Splicing)?;
        // Counted facts, not timers: which documents this build lowered and which it took from
        // the memo. A wall-clock threshold cannot state "this edit lowered exactly one document".
        let documents_reused = products.iter().filter(|(_, reused)| *reused).count();
        let documents_lowered = products.len() - documents_reused;
        for ((document, _, _, _), (lowered, _)) in documents.iter().zip(products.iter()) {
            builder.splice(*document, lowered).map_err(|error| {
                CoordinatorError::construction(
                    crate::ConstructionPhase::Splicing,
                    [builder.documents[document.index()].identity.as_ref()],
                    error,
                )
            })?;
        }
        drop(products);
        if controls.release_lowering {
            if let Some(memo) = memo {
                memo.clear();
            }
        }
        let (storage, sources) = builder.freeze();
        let lowering = lowering_started.elapsed();
        let resolution_started = Instant::now();
        let (model, sources, semantic) = phase::build_model(
            storage,
            sources,
            policy,
            standard_library_availability,
            library.map(|library| &library.settled),
            reported,
            schedule,
            controls,
        )?;
        let resolution = resolution_started.elapsed();
        Ok((
            model,
            sources,
            BuildPhaseDurations {
                parse,
                lowering,
                resolution,
                semantic,
                sources_parsed,
                documents_lowered,
                documents_reused,
            },
        ))
    }

    /// A parsed handle is admitted as it is (two reference-count bumps); text is parsed here,
    /// the cold path for stateless callers.
    ///
    /// The returned flag reports whether this source was parsed by the build itself, so a
    /// caller can observe that pre-parsed handles are admitted without a second parse.
    fn parse_source(source: OwnedSourceRecord) -> Result<(AdmittedSource, bool), CoordinatorError> {
        let mut parsed_here = true;
        let (tree, errors) = match source.payload {
            crate::SourcePayload::Parsed(parsed) => {
                if parsed.language() != source.language {
                    return Err(CoordinatorError::construction(
                        crate::ConstructionPhase::SourceAdmission,
                        [source.identity.as_ref()],
                        format_args!(
                            "parsed source language {:?} differs from admitted language {:?}",
                            parsed.language(),
                            source.language
                        ),
                    ));
                }
                parsed_here = false;
                parsed.admission_parts()
            }
            crate::SourcePayload::Pending(document) => match source.syntax {
                Some(syntax) => syntax.parse(&document).admission_parts(),
                None => crate::syntax::ParsedSource::parse_text(
                    document.content().to_owned(),
                    document.digest(),
                    document.language(),
                )
                .admission_parts(),
            },
            crate::SourcePayload::Text(content) => {
                let result = sysml_v2_parser::parse_for_editor_owned_with_name_language(
                    content,
                    crate::syntax::parser_name_language(source.language),
                );
                (Arc::new(result.document), result.errors)
            }
        };
        Ok((
            (
                source.identity,
                source.role,
                source.language,
                source.digest,
                tree,
                errors,
            ),
            parsed_here,
        ))
    }
}

/// Obtains each admitted document's lowering product, from the memo where one is held.
///
/// A parallel schedule lowers the misses concurrently: each document's walk touches only its own
/// arenas, so the products are independent, and they are spliced afterwards in admission order.
fn lower_documents(
    documents: &[(
        DocumentIdx,
        SourceLanguage,
        ContentDigest,
        Arc<ParsedDocument>,
    )],
    document_identities: &[&str],
    memo: Option<&LoweringMemo>,
    generation: Option<crate::lower::memo::MemoGeneration>,
    schedule: BuildSchedule,
    controls: BuildControls<'_>,
) -> Result<Vec<(Arc<LoweredDocument>, bool)>, CoordinatorError> {
    let lower_one = |(document, language, digest, parsed): &(
        DocumentIdx,
        SourceLanguage,
        ContentDigest,
        Arc<ParsedDocument>,
    )| {
        controls.checkpoint(crate::ConstructionPhase::Lowering)?;
        match (memo, generation) {
            (Some(memo), Some(generation)) => memo.lower(*language, *digest, generation, parsed),
            _ => crate::lower::document::lower_document(Arc::clone(parsed), *language)
                .map(|lowered| (Arc::new(lowered), false)),
        }
        .map_err(|error| {
            CoordinatorError::construction(
                crate::ConstructionPhase::Lowering,
                [document_identities[document.index()]],
                error,
            )
        })
    };
    let result = match schedule {
        BuildSchedule::Sequential => documents.iter().map(lower_one).collect(),
        BuildSchedule::Parallel => {
            use rayon::prelude::*;
            documents.par_iter().map(lower_one).collect()
        }
    };
    // Completed per-document lowering products remain valid. Even an interrupted generation
    // sweeps older entries, so cancelled work cannot retain an unbounded revision history.
    if let (Some(memo), Some(generation)) = (memo, generation) {
        memo.retain(generation);
    }
    result
}

type AdmittedSource = (
    Box<str>,
    SourceRole,
    SourceLanguage,
    ContentDigest,
    Arc<ParsedDocument>,
    Vec<ParseError>,
);
