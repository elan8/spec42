//! The standard views that fit an element, and the view an `AddView` edit declares for one.
//!
//! A novice should not have to know which view definition shows an element, what to expose or
//! what to render. Each element kind has views that fit it, and a view is placed right after its
//! subject, in the same namespace. Only standard SysML is written: the
//! satisfaction matrix is suggested only where its rendering library is already in use.

use super::{EditRefusal, NewMember, SemanticModel};
use crate::model::DeclarationId;
use crate::{DiagramViewKind, ElementKind, SymbolId};

/// A view that fits an element of some kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SuggestedView {
    /// A package's members, in a General View.
    PackageContents,
    /// The requirements a package holds, as a General View rendered as an element table.
    RequirementsTable,
    /// Which features satisfy the requirements in a package, as a satisfaction matrix.
    SatisfactionMatrix,
    /// A use case with its actors, subject and included cases, in a General View.
    UseCase,
    /// A part and everything it holds, in a General View.
    PartStructure,
    /// A part's nested parts, ports and connections, in an Interconnection View.
    PartInterconnection,
    /// A state machine, in a State Transition View.
    StateMachine,
    /// An action's steps and flows, in an Action Flow View.
    ActionFlow,
}

/// How a view exposes its subject.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Exposure {
    /// `expose X;`
    Element,
    /// `expose X::*;`: its members.
    Members,
    /// `expose X::**;`: it and everything it holds.
    Recursive,
}

impl SuggestedView {
    /// The kind of view, from the standard view definition that types it.
    pub fn kind(self) -> DiagramViewKind {
        match self {
            Self::PackageContents
            | Self::RequirementsTable
            | Self::UseCase
            | Self::PartStructure => DiagramViewKind::General,
            Self::SatisfactionMatrix => DiagramViewKind::Grid,
            Self::PartInterconnection => DiagramViewKind::Interconnection,
            Self::StateMachine => DiagramViewKind::StateTransition,
            Self::ActionFlow => DiagramViewKind::ActionFlow,
        }
    }

    /// What the view shows, as a menu names it.
    pub fn label(self) -> &'static str {
        match self {
            Self::PackageContents => "General View of its contents",
            Self::RequirementsTable => "Requirements table",
            Self::SatisfactionMatrix => "Satisfaction matrix",
            Self::UseCase => "General View of the use case",
            Self::PartStructure => "General View of its structure",
            Self::PartInterconnection => "Interconnection View",
            Self::StateMachine => "State Transition View",
            Self::ActionFlow => "Action Flow View",
        }
    }

    /// Ends the derived view name: `vehicle` + `Structure`.
    fn suffix(self) -> &'static str {
        match self {
            Self::PackageContents => "Contents",
            Self::RequirementsTable => "Table",
            Self::SatisfactionMatrix => "Matrix",
            Self::UseCase => "View",
            Self::PartStructure => "Structure",
            Self::PartInterconnection => "Connections",
            Self::StateMachine => "States",
            Self::ActionFlow => "Flow",
        }
    }

    fn definition(self) -> &'static str {
        match self.kind() {
            DiagramViewKind::General => "StandardViewDefinitions::GeneralView",
            DiagramViewKind::Interconnection => "StandardViewDefinitions::InterconnectionView",
            DiagramViewKind::ActionFlow => "StandardViewDefinitions::ActionFlowView",
            DiagramViewKind::StateTransition => "StandardViewDefinitions::StateTransitionView",
            DiagramViewKind::Sequence => "StandardViewDefinitions::SequenceView",
            DiagramViewKind::Browser => "StandardViewDefinitions::BrowserView",
            DiagramViewKind::Grid => "StandardViewDefinitions::GridView",
            DiagramViewKind::Geometry => "StandardViewDefinitions::GeometryView",
        }
    }

    fn rendering(self) -> Option<&'static str> {
        match self {
            Self::RequirementsTable => Some("Views::asElementTable"),
            Self::SatisfactionMatrix => Some("Spec42ViewRenderings::asSatisfactionMatrix"),
            _ => None,
        }
    }

    fn exposure(self) -> Exposure {
        match self {
            Self::PackageContents | Self::RequirementsTable => Exposure::Members,
            Self::SatisfactionMatrix | Self::UseCase | Self::PartStructure => Exposure::Recursive,
            Self::PartInterconnection | Self::StateMachine | Self::ActionFlow => Exposure::Element,
        }
    }

    /// The views that fit an element of `kind`, in the order a menu offers them. Kinds are
    /// matched exactly, not by conformance: views, renderings and connections are parts too in
    /// SysML, and a calculation is an action. An `exhibit state` is a state and a `perform`
    /// action an action.
    fn fitting(kind: ElementKind) -> &'static [Self] {
        match kind {
            ElementKind::Package => &[
                Self::RequirementsTable,
                Self::SatisfactionMatrix,
                Self::PackageContents,
            ],
            ElementKind::UseCaseDefinition | ElementKind::UseCaseUsage => &[Self::UseCase],
            ElementKind::PartDefinition | ElementKind::PartUsage => {
                &[Self::PartInterconnection, Self::PartStructure]
            }
            ElementKind::StateDefinition
            | ElementKind::StateUsage
            | ElementKind::ExhibitStateUsage => &[Self::StateMachine],
            ElementKind::ActionDefinition
            | ElementKind::ActionUsage
            | ElementKind::PerformActionUsage => &[Self::ActionFlow],
            _ => &[],
        }
    }
}

/// A view that fits an element, and the authored view that already shows it that way, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewSuggestion {
    pub view: SuggestedView,
    pub existing: Option<SymbolId>,
}

impl<D> SemanticModel<D> {
    /// The views that fit `subject`, a workspace element: none for a library element or a kind
    /// no standard view shows on its own.
    pub(crate) fn view_suggestions(&self, subject: SymbolId) -> Box<[ViewSuggestion]> {
        let Ok(declaration) = self.editable_declaration(subject) else {
            return Box::default();
        };
        let Some(kind) = self.view_subject_kind(declaration) else {
            return Box::default();
        };
        SuggestedView::fitting(kind)
            .iter()
            .copied()
            .filter(|view| self.view_fits(declaration, *view))
            .map(|view| ViewSuggestion {
                view,
                existing: self.existing_view(declaration, view),
            })
            .collect()
    }

    /// Plan the `view` that shows `subject` as `view`, right after it. Named by `value`, or else
    /// after its subject.
    pub(super) fn plan_add_view(
        &self,
        subject: SymbolId,
        view: SuggestedView,
        value: Option<&str>,
    ) -> Result<super::EditPlan, EditRefusal> {
        let declaration = self.editable_declaration(subject)?;
        let kind = self
            .view_subject_kind(declaration)
            .ok_or(EditRefusal::Unresolved)?;
        if !SuggestedView::fitting(kind).contains(&view) || !self.view_fits(declaration, view) {
            return Err(EditRefusal::NotSuggested);
        }
        if self.existing_view(declaration, view).is_some() {
            return Err(EditRefusal::ViewExists);
        }
        // Declared beside its subject, never inside it: a view inside a package it exposes the
        // members of would show itself. A view is a package member: one declared in a definition
        // or usage would be a feature of every occurrence of it, so the view of a nested element
        // goes after the outermost element holding it, in their package.
        let mut sibling = declaration;
        let mut owner = self.storage.declaration(declaration).and_then(|d| d.owner);
        while let Some(current) = owner {
            let Some(held_by) = self.storage.declaration(current) else {
                break;
            };
            if matches!(
                held_by.kind,
                crate::model::DeclarationKind::Namespace
                    | crate::model::DeclarationKind::Package
                    | crate::model::DeclarationKind::LibraryPackage
            ) {
                break;
            }
            sibling = current;
            owner = held_by.owner;
        }
        let name = match value.filter(|name| !name.is_empty()) {
            Some(name) => {
                self.check_name_in(owner, name, None)?;
                name.to_owned()
            }
            None => self.unused_view_name(owner, declaration, view)?,
        };
        let spell = |target: DeclarationId| -> Result<Box<str>, EditRefusal> {
            match owner {
                Some(owner) => self.reference_spelling(owner, target),
                None => self.normative_qualified_name(target, 0).map(Into::into),
            }
            .ok_or(EditRefusal::Ambiguous)
        };
        let definition = self
            .library_element(view.definition())
            .ok_or(EditRefusal::Unresolved)?;
        let rendering = view
            .rendering()
            .map(|rendering| {
                self.library_element(rendering)
                    .ok_or(EditRefusal::Unresolved)
                    .and_then(spell)
            })
            .transpose()?;
        let subject = spell(declaration)?;
        let expose = match view.exposure() {
            Exposure::Element => subject,
            Exposure::Members => format!("{subject}::*").into_boxed_str(),
            Exposure::Recursive => format!("{subject}::**").into_boxed_str(),
        };
        let member = NewMember::View {
            name: name.clone().into_boxed_str(),
            definition: spell(definition)?,
            expose,
            rendering,
        };
        let created = match owner {
            Some(owner) => self.created_name(owner, Some(&name)),
            None => Some(name.into_boxed_str()),
        };
        Ok(super::EditPlan::InsertAfter {
            sibling: self
                .declaration_extent(sibling)
                .ok_or(EditRefusal::Incomplete)?,
            member,
            created,
        })
    }

    /// Elements of a model without authored views to suggest views of: the top-level elements
    /// of its workspace documents and the members of top-level packages, those that some view
    /// fits and none shows yet, in source order, at most `limit`. Each with where its name is
    /// declared.
    pub(crate) fn suggested_view_subjects(
        &self,
        limit: usize,
    ) -> Box<[(SymbolId, crate::SourceLocation)]> {
        use crate::model::DeclarationKind;
        let top_level = |id: DeclarationId| {
            self.storage.declaration(id).is_some_and(|declaration| {
                declaration.owner.is_none_or(|owner| {
                    self.storage
                        .declaration(owner)
                        .is_some_and(|owner| owner.kind == DeclarationKind::Namespace)
                })
            })
        };
        // Workspace documents only, so the bundled libraries are never walked.
        let workspace = (0..self.storage.documents.len())
            .filter_map(|index| crate::model::DocumentIdx::from_index(index).ok())
            .filter(|document| {
                self.storage
                    .document(*document)
                    .is_some_and(|record| record.role == source_identity::SourceRole::Workspace)
            })
            .flat_map(|document| {
                self.documents
                    .document_declarations(document)
                    .iter()
                    .copied()
            })
            .filter(|id| top_level(*id))
            .collect::<Vec<_>>();
        let mut candidates = Vec::new();
        for id in workspace {
            let members = if self.view_subject_kind(id) == Some(ElementKind::Package) {
                self.child_declarations(id).to_vec()
            } else {
                Vec::new()
            };
            for candidate in std::iter::once(id).chain(members) {
                if let (Some(symbol), Some(target)) = (
                    self.symbol_id(candidate),
                    self.declaration_target(candidate),
                ) {
                    candidates.push((symbol, target.location));
                }
            }
        }
        // In source order, so the views of only as many elements as are suggested are sought.
        candidates.sort_by(|left, right| self.location_order(&left.1, &right.1));
        candidates
            .into_iter()
            .filter(|(symbol, _)| {
                self.view_suggestions(*symbol)
                    .iter()
                    .any(|suggestion| suggestion.existing.is_none())
            })
            .take(limit)
            .collect()
    }

    fn view_subject_kind(&self, declaration: DeclarationId) -> Option<ElementKind> {
        self.storage
            .declaration(declaration)
            .map(|declaration| crate::model::element_kind::element_kind(declaration.kind))
    }

    /// Whether `view` has something to show of `subject` here: a requirements view needs
    /// requirements in the package, a matrix also its rendering library.
    fn view_fits(&self, subject: DeclarationId, view: SuggestedView) -> bool {
        let holds_requirements = || {
            self.child_declarations(subject).iter().any(|member| {
                matches!(
                    self.view_subject_kind(*member),
                    Some(ElementKind::RequirementUsage | ElementKind::RequirementDefinition)
                )
            })
        };
        let library = |name: &str| self.library_element(name).is_some();
        let shows_something = match view {
            SuggestedView::RequirementsTable | SuggestedView::SatisfactionMatrix => {
                holds_requirements()
            }
            _ => true,
        };
        shows_something && library(view.definition()) && view.rendering().is_none_or(library)
    }

    /// The one element a fully qualified name names from the root namespace, as a library
    /// declares it.
    fn library_element(&self, qualified: &str) -> Option<DeclarationId> {
        match self
            .resolve_qualifier_scopes(None, qualified)
            .ok()?
            .as_slice()
        {
            [element] => Some(*element),
            _ => None,
        }
    }

    /// A workspace view that already shows `subject` the way `view` would: typed by the same
    /// view definition, rendered the same way, and exposing the subject in the same form.
    ///
    /// Found from the subject's own references, so its cost is the number of references to the
    /// subject, never the size of the model: an `expose` names the subject, and the view owns the
    /// `expose`.
    fn existing_view(&self, subject: DeclarationId, view: SuggestedView) -> Option<SymbolId> {
        use crate::model::{DeclarationKind, ReferenceKind};
        let definition = self.symbol_id(self.library_element(view.definition())?)?;
        let rendering = view
            .rendering()
            .and_then(|rendering| self.symbol_id(self.library_element(rendering)?));
        let exposure = view.exposure();
        self.reverse_references
            .references(subject)
            .iter()
            .filter_map(|id| {
                let reference = self.storage.references.get(id.index())?;
                let form = match (reference.flags.wildcard, reference.flags.recursive) {
                    (false, false) => Exposure::Element,
                    (true, false) => Exposure::Members,
                    (false, true) => Exposure::Recursive,
                    (true, true) => return None,
                };
                let expose = self.storage.declaration(reference.source)?;
                (reference.kind == ReferenceKind::ViewExpose
                    && form == exposure
                    && expose.kind == DeclarationKind::Expose)
                    .then_some(expose.owner?)
            })
            .filter(|owner| {
                self.storage
                    .declaration(*owner)
                    .is_some_and(|declaration| declaration.kind == DeclarationKind::ViewUsage)
                    && self.editable_declaration_id(*owner)
            })
            .filter_map(|owner| self.symbol_id(owner))
            .find(|candidate| {
                self.typed_by_definition(*candidate, definition)
                    && matches!(
                        self.view_rendering(*candidate).answer,
                        crate::QueryAnswer::Resolved(found)
                            if found.as_ref().map(|found| found.referenced_rendering) == rendering
                    )
            })
    }

    /// Whether `view` is typed by `definition`, directly or through a definition that
    /// specializes it.
    fn typed_by_definition(&self, view: SymbolId, definition: SymbolId) -> bool {
        let crate::QueryAnswer::Resolved(types) = self.direct_types(view).answer else {
            return false;
        };
        types.iter().any(|typing| {
            typing.symbol == definition
                || matches!(
                    self.all_supertypes(typing.symbol, crate::SpecializationScope::Subclassification)
                        .answer,
                    crate::QueryAnswer::Resolved(supertypes) if supertypes.contains(&definition)
                )
        })
    }

    fn editable_declaration_id(&self, id: DeclarationId) -> bool {
        self.storage
            .declaration(id)
            .and_then(|declaration| self.storage.document(declaration.document))
            .is_some_and(|document| document.role == source_identity::SourceRole::Workspace)
    }

    /// `<subject><Suffix>`, starting lower case as a usage's name does, with a number added
    /// when another member of `owner` has that name.
    fn unused_view_name(
        &self,
        owner: Option<DeclarationId>,
        subject: DeclarationId,
        view: SuggestedView,
    ) -> Result<String, EditRefusal> {
        let subject_name = self
            .effective_name(subject)
            .filter(|name| crate::diagnose::valid_identifier(name))
            .unwrap_or("element");
        let mut base = String::new();
        let mut characters = subject_name.chars();
        if let Some(first) = characters.next() {
            base.extend(first.to_lowercase());
            base.push_str(characters.as_str());
        }
        base.push_str(view.suffix());
        (1..)
            .map(|ordinal| match ordinal {
                1 => base.clone(),
                ordinal => format!("{base}{ordinal}"),
            })
            .take(100)
            .find(|name| self.check_name_in(owner, name, None).is_ok())
            .ok_or(EditRefusal::InvalidName)
    }
}
