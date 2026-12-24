//! The publication service: canonical construction of an immutable publication from admitted
//! documents, library-stratum reuse, and the session a long-lived host drives it through.
//!
//! A batch host calls [`PublicationService::publish`]. An editor host keeps a
//! [`PublicationSession`] inside its own state, starts a build with
//! [`PublicationSession::begin_build`], constructs it off its executor with
//! [`PublicationService::construct`], and admits the result at the session's barrier.

use std::sync::Arc;

use sysml_resolution::publication::PublicationAuthority;

use crate::resolved_slice::{BuildMeasurements, PublicationIdentity, PublishedModel};
use crate::source::SourceDocument;
use crate::syntax::SyntaxService;
use crate::StandardLibraryAvailability;

pub use sysml_resolution::publication::{
    AnalysisStatus, BuildCancellation, BuildToken, InputRevisionToken, PublicationBuildFailure,
    PublicationFailureStage, PublicationOutcome, PublicationToken, Published, SessionLifecycle,
};

/// The lifecycle and publication barrier of one host session, publishing [`PublishedModel`]s.
pub type PublicationSession = sysml_resolution::publication::Session<PublishedModel>;

impl Published for PublishedModel {
    fn identity(&self) -> &PublicationIdentity {
        self.publication().identity()
    }
}

/// An immutable, dependency-complete request whose identity is known before it is built.
#[derive(Debug)]
pub struct PreparedPublication {
    inner: sysml_resolution::publication::PreparedPublication,
    documents: Vec<SourceDocument>,
}

impl PreparedPublication {
    pub fn identity(&self) -> &PublicationIdentity {
        self.inner.identity()
    }
}

/// A build a session has started: the token that will admit it, and the request to construct.
#[derive(Debug)]
pub struct SemanticBuild {
    token: BuildToken,
    prepared: PreparedPublication,
}

impl SemanticBuild {
    pub fn new(token: BuildToken, prepared: PreparedPublication) -> Self {
        Self { token, prepared }
    }

    pub fn token(&self) -> &BuildToken {
        &self.token
    }
}

/// A constructed build waiting at the session's barrier.
#[derive(Debug)]
pub struct SemanticBuildCompletion {
    token: BuildToken,
    result: Result<Arc<PublishedModel>, PublicationBuildFailure>,
    measurements: Option<BuildMeasurements>,
}

impl SemanticBuildCompletion {
    pub fn token(&self) -> &BuildToken {
        &self.token
    }

    pub fn failure(&self) -> Option<&PublicationBuildFailure> {
        self.result
            .as_ref()
            .err()
            .filter(|failure| !failure.is_cancelled())
    }

    /// Timings and counted facts recorded by canonical phase owners for a successful build.
    /// Failed constructions have no complete phase measurement and return `None`.
    pub fn measurements(&self) -> Option<&BuildMeasurements> {
        self.measurements.as_ref()
    }

    /// Admit this completion at `session`'s barrier.
    pub fn admit(self, session: &mut PublicationSession) -> PublicationOutcome {
        if self
            .result
            .as_ref()
            .is_err_and(|failure| failure.is_cancelled())
        {
            session.admit_cancelled(&self.token)
        } else {
            session.admit(&self.token, self.result)
        }
    }
}

/// Handle on the publication authority. Cheap to clone; all clones share one authority and its
/// library-stratum reuse.
#[derive(Debug, Clone)]
pub struct PublicationService {
    inner: Arc<PublicationAuthority>,
}

impl PublicationService {
    pub fn new(syntax: &SyntaxService) -> Self {
        Self {
            inner: Arc::new(PublicationAuthority::new(Arc::clone(syntax.authority()))),
        }
    }

    /// A service that does not keep lowering products between publications: less memory while a
    /// publication resolves, and more work for the next one. Published models are the same.
    pub fn releasing_lowering(syntax: &SyntaxService) -> Self {
        Self {
            inner: Arc::new(PublicationAuthority::releasing_lowering(Arc::clone(
                syntax.authority(),
            ))),
        }
    }

    /// Publishes the exact admitted source set, reusing a solved library only when its complete
    /// canonical identity is unchanged.
    pub fn publish(
        &self,
        documents: &[SourceDocument],
        reported_documents: impl IntoIterator<Item = Box<str>>,
    ) -> Result<Arc<PublishedModel>, PublicationBuildFailure> {
        self.publish_with_standard_library_availability(
            documents,
            StandardLibraryAvailability::Unavailable,
            reported_documents,
        )
    }

    pub fn publish_with_standard_library_availability(
        &self,
        documents: &[SourceDocument],
        standard_library_availability: StandardLibraryAvailability,
        reported_documents: impl IntoIterator<Item = Box<str>>,
    ) -> Result<Arc<PublishedModel>, PublicationBuildFailure> {
        self.inner
            .publish_with_standard_library_availability(
                documents,
                standard_library_availability,
                reported_documents,
            )
            .map(|inner| Arc::new(PublishedModel::from_resolution(inner, documents)))
    }

    /// Publishes through this process's authority and returns measurements captured by the phase
    /// owners. Intended for benchmark/reporting hosts; it has identical semantics to `publish`.
    pub fn publish_measured(
        &self,
        documents: &[SourceDocument],
        reported_documents: impl IntoIterator<Item = Box<str>>,
    ) -> Result<(Arc<PublishedModel>, BuildMeasurements), PublicationBuildFailure> {
        self.publish_measured_with_standard_library_availability(
            documents,
            StandardLibraryAvailability::Unavailable,
            reported_documents,
        )
    }

    pub fn publish_measured_with_standard_library_availability(
        &self,
        documents: &[SourceDocument],
        standard_library_availability: StandardLibraryAvailability,
        reported_documents: impl IntoIterator<Item = Box<str>>,
    ) -> Result<(Arc<PublishedModel>, BuildMeasurements), PublicationBuildFailure> {
        self.inner
            .publish_measured_with_standard_library_availability(
                documents,
                standard_library_availability,
                reported_documents,
            )
            .map(|(inner, measurements)| {
                (
                    Arc::new(PublishedModel::from_resolution(inner, documents)),
                    measurements,
                )
            })
    }

    /// Sequential counterpart used only by determinism tests and controlled benchmark tooling.
    #[doc(hidden)]
    pub fn publish_measured_sequential_for_testing(
        &self,
        documents: &[SourceDocument],
        reported_documents: impl IntoIterator<Item = Box<str>>,
    ) -> Result<(Arc<PublishedModel>, BuildMeasurements), PublicationBuildFailure> {
        self.publish_measured_sequential_with_standard_library_availability_for_testing(
            documents,
            StandardLibraryAvailability::Unavailable,
            reported_documents,
        )
    }

    #[doc(hidden)]
    pub fn publish_measured_sequential_with_standard_library_availability_for_testing(
        &self,
        documents: &[SourceDocument],
        standard_library_availability: StandardLibraryAvailability,
        reported_documents: impl IntoIterator<Item = Box<str>>,
    ) -> Result<(Arc<PublishedModel>, BuildMeasurements), PublicationBuildFailure> {
        self.inner
            .publish_measured_sequential_with_standard_library_availability_for_testing(
                documents,
                standard_library_availability,
                reported_documents,
            )
            .map(|(inner, measurements)| {
                (
                    Arc::new(PublishedModel::from_resolution(inner, documents)),
                    measurements,
                )
            })
    }

    /// Prepares the canonical request without parsing or building it.
    pub fn prepare(
        &self,
        documents: &[SourceDocument],
        reported_documents: impl IntoIterator<Item = Box<str>>,
    ) -> Result<PreparedPublication, PublicationBuildFailure> {
        self.prepare_with_standard_library_availability(
            documents,
            StandardLibraryAvailability::Unavailable,
            reported_documents,
        )
    }

    pub fn prepare_with_standard_library_availability(
        &self,
        documents: &[SourceDocument],
        standard_library_availability: StandardLibraryAvailability,
        reported_documents: impl IntoIterator<Item = Box<str>>,
    ) -> Result<PreparedPublication, PublicationBuildFailure> {
        self.inner
            .prepare_with_standard_library_availability(
                documents,
                standard_library_availability,
                reported_documents,
            )
            .map(|inner| PreparedPublication {
                inner,
                documents: documents.to_vec(),
            })
    }

    pub fn prepare_cancellable(
        &self,
        documents: &[SourceDocument],
        availability: StandardLibraryAvailability,
        reported: impl IntoIterator<Item = Box<str>>,
        cancellation: &BuildCancellation,
    ) -> Result<PreparedPublication, PublicationBuildFailure> {
        self.inner
            .prepare_cancellable(documents, availability, reported, cancellation)
            .map(|inner| PreparedPublication {
                inner,
                documents: documents.to_vec(),
            })
    }

    /// Performs the expensive construction. Call it off the host's executor; it parses any
    /// document the memo does not hold and resolves the model.
    pub fn construct(&self, build: SemanticBuild) -> SemanticBuildCompletion {
        let (result, measurements) = match build
            .prepared
            .inner
            .with_cancellation(build.token.cancellation().clone())
            .build_measured()
        {
            Ok((inner, measurements)) => (
                Ok(Arc::new(PublishedModel::from_resolution(
                    inner,
                    &build.prepared.documents,
                ))),
                Some(measurements),
            ),
            Err(error) => (Err(error), None),
        };
        SemanticBuildCompletion {
            token: build.token,
            result,
            measurements,
        }
    }

    /// A cold session seeded with an empty publication.
    pub fn session_empty(&self) -> PublicationSession {
        PublicationSession::new(
            self.publish(&[], [])
                .expect("an empty initial semantic publication must be constructible"),
        )
    }

    /// A cold session seeded with a publication the host built beforehand.
    pub fn session_seeded(&self, initial: Arc<PublishedModel>) -> PublicationSession {
        PublicationSession::new(initial)
    }
}
