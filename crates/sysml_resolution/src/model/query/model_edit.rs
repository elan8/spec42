//! Model edits requested from a view, planned against one publication.
//!
//! A view addresses what the modeller changes by semantic identity; this module decides whether
//! that change can be written unambiguously and, if so, which authored sites carry it. It is the
//! only owner of that decision. Where the change goes in the text, and how it is spelled there, is
//! materialized from the syntax tree by the editor layer, never here.

use crate::model::{DeclarationId, DeclarationKind};

mod view_suggestion;
use crate::{AnnotationForm, NavigationTarget, OccurrenceRole, SourceLocation, SymbolId};
use source_identity::SourceRole;
pub use view_suggestion::{SuggestedView, ViewSuggestion};

use crate::model::resolver::SemanticModel;

/// What a view asks to change, addressed by semantic identity.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EditTarget {
    /// The element's declared name, and every reference to it.
    Name(SymbolId),
    /// The element's declared short name (`<id>`), and every reference that spells it.
    ShortName(SymbolId),
    /// The element's single authored `doc` comment.
    Documentation(SymbolId),
    /// A new requirement usage, named by the value, in the namespace `view` exposes by wildcard,
    /// so that it becomes a row of the view's table.
    AddRequirement { view: SymbolId },
    /// The element's whole declaration.
    Delete(SymbolId),
    /// A new usage of `kind`, named by the value, as the last member of `owner`.
    AddUsage {
        owner: SymbolId,
        kind: UsageKind,
        /// The definition the usage is typed by, when one was chosen.
        typed_by: Option<SymbolId>,
    },
    /// An `expose` of `element` in `view`, so that the view shows it.
    AddExpose { view: SymbolId, element: SymbolId },
    /// A `connect from to to;` member between two features in context. Each end is an occurrence
    /// path from a view root to the connected port or part, as an interconnection view draws it.
    Connect {
        from: Box<[SymbolId]>,
        to: Box<[SymbolId]>,
        /// The interface definition the connection is typed by: an `interface` usage instead of
        /// a plain `connect`.
        interface: Option<SymbolId>,
    },
    /// A `satisfy requirement by by;` member, in the nearest namespace that owns both ends.
    AddSatisfy { requirement: SymbolId, by: SymbolId },
    /// The value `feature` is given where `owner` declares it. A value written on a definition
    /// and inherited by `owner` is not `owner`'s to edit.
    FeatureValue { owner: SymbolId, feature: SymbolId },
    /// A `view` that shows `subject` as `view`, named by the value or else after its subject,
    /// declared right after the subject in the same namespace.
    AddView {
        subject: SymbolId,
        view: SuggestedView,
    },
}

/// Why an edit cannot be written. Each refusal is final for the publication it was made against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditRefusal {
    /// The publication is partial, so its facts cannot be made authoritative in source.
    Incomplete,
    /// The identity names nothing in this publication.
    Unresolved,
    /// The element is declared in a library document, which a model edit never changes.
    Library,
    /// The value shown is not authored on this element: it is inherited, implied or absent.
    NotAuthored,
    /// More than one authored site could carry the change.
    Ambiguous,
    /// The new name is not a valid identifier.
    InvalidName,
    /// The new name collides with these members of the same namespace.
    Collision(Box<[NavigationTarget]>),
    /// The element has no authored site of this kind to change.
    Absent,
    /// Elements outside the target still refer to it, at these locations.
    Referenced(Box<[SourceLocation]>),
    /// An end of the new relationship is not an element of the kind that end relates.
    WrongEnd,
    /// The view does not fit the element, or has nothing of it to show.
    NotSuggested,
    /// A view already shows the element that way.
    ViewExists,
    /// The owner cannot own a member of the requested kind.
    NotOwnable,
    /// The view's filters exclude the element, so exposing it would not show it.
    Filtered,
    /// The view already exposes the element.
    AlreadyExposed,
    /// The chosen type is not a definition a usage of the requested kind can be typed by.
    WrongType,
    /// A connection end is not a port or part usage, or one end contains the other.
    NotConnectable,
}

impl EditRefusal {
    /// A stable code for hosts and tests.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Incomplete => "incomplete",
            Self::Unresolved => "unresolved",
            Self::Library => "library",
            Self::NotAuthored => "not-authored",
            Self::Ambiguous => "ambiguous",
            Self::InvalidName => "invalid-name",
            Self::Collision(_) => "collision",
            Self::Absent => "absent",
            Self::Referenced(_) => "referenced",
            Self::WrongEnd => "wrong-end",
            Self::NotSuggested => "not-suggested",
            Self::ViewExists => "view-exists",
            Self::NotOwnable => "not-ownable",
            Self::Filtered => "filtered",
            Self::AlreadyExposed => "already-exposed",
            Self::WrongType => "wrong-type",
            Self::NotConnectable => "not-connectable",
        }
    }

    /// What the modeller is told, for `target`.
    pub fn message(&self, target: &EditTarget) -> &'static str {
        match (self, target) {
            (Self::Incomplete, _) => {
                "The model has errors or unsupported syntax. Fix them before editing from a view."
            }
            (Self::Unresolved, _) => "The selected element is no longer in the model.",
            (Self::Library, _) => "The element is declared in a library, which is read-only.",
            (Self::NotAuthored, EditTarget::FeatureValue { .. }) => {
                "The value is not written on this element. It is inherited or computed; edit it where it is declared."
            }
            (Self::NotAuthored, _) => "The selected value is not written on this element.",
            (Self::Ambiguous, EditTarget::Documentation(_)) => {
                "The element has more than one documentation block. Edit the intended block in the source."
            }
            (Self::Ambiguous, EditTarget::AddRequirement { .. }) => {
                "The view exposes the members of more than one namespace. Add the element in the source."
            }
            (Self::Ambiguous, _) => {
                "More than one declaration could carry this change. Edit it in the source."
            }
            (Self::InvalidName, _) => "The new name is not a valid SysML name.",
            (Self::Collision(_), _) => "Another member of the same namespace already has that name.",
            (Self::Absent, EditTarget::Documentation(_)) => {
                "The element has no documentation block to edit."
            }
            (Self::Absent, EditTarget::FeatureValue { .. }) => {
                "The feature has no value written on this element."
            }
            (Self::Absent, EditTarget::Name(_)) => "The element has no declared name.",
            (Self::Absent, EditTarget::AddRequirement { .. }) => {
                "The view exposes no package's members (`expose Package::*`), so a new element would not appear in it."
            }
            (Self::Absent, EditTarget::AddUsage { .. }) => {
                "The selected element has no declaration to add a member to."
            }
            (Self::Absent, EditTarget::Delete(_)) => "The element has no declaration to delete.",
            (Self::Absent, EditTarget::AddSatisfy { .. }) => {
                "The requirement and the element share no namespace to declare the relationship in."
            }
            (Self::Filtered, _) => "The view's filters exclude the element, so exposing it would not show it.",
            (Self::AlreadyExposed, _) => "The view already exposes the element.",
            (Self::Absent, EditTarget::AddExpose { .. }) => {
                "The view has no declaration in the model to add an exposure to."
            }
            (
                Self::NotConnectable,
                EditTarget::Connect {
                    interface: Some(_),
                    ..
                },
            ) => "An interface connects two ports.",
            (Self::NotConnectable, _) => {
                "Only two distinct ports or parts, neither inside the other, can be connected."
            }
            (Self::Absent, EditTarget::Connect { .. }) => {
                "The two ends share no element to declare the connection in."
            }
            (Self::WrongType, _) => "The chosen type cannot type a usage of that kind.",
            (Self::NotOwnable, _) => "The selected element cannot own a member of that kind.",
            (Self::Referenced(_), EditTarget::ShortName(_)) => {
                "References use this short name. Change them before removing it."
            }
            (Self::Referenced(_), _) => {
                "Other elements refer to this element or its members. Remove those references first."
            }
            (Self::Absent, EditTarget::ShortName(_)) => {
                "The element has no declared name to place a short name before."
            }
            (Self::WrongEnd, _) => {
                "A satisfy relationship relates a requirement to a feature that satisfies it."
            }
            (Self::Absent, EditTarget::AddView { .. }) => {
                "The element has no declaration to place a view by."
            }
            (Self::NotSuggested, _) => "That view does not show this element.",
            (Self::ViewExists, _) => "A view already shows this element that way. Open it instead."
        }
    }
}

/// The authored sites an edit changes. Anchors only: no file text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditPlan {
    /// The declared name and every reference, as rename computes them.
    Rename {
        declaration: SourceLocation,
        occurrences: Box<[SourceLocation]>,
    },
    /// The body of one `doc` comment, between its delimiters.
    DocumentationBody { body: SourceLocation },
    /// One authored value expression.
    Expression { expression: SourceLocation },
    /// A new member at the end of the body of `owner`'s declaration.
    InsertMember {
        owner: SourceLocation,
        member: NewMember,
        /// The qualified name of the element the insertion declares, when it is named and a
        /// value was given: how a view finds it after the edit.
        created: Option<Box<str>>,
    },
    /// A new member right after `sibling`'s declaration, in the same namespace.
    InsertAfter {
        sibling: SourceLocation,
        member: NewMember,
        /// The qualified name of the element the insertion declares.
        created: Option<Box<str>>,
    },
    /// A whole declaration, removed.
    DeleteDeclaration { declaration: SourceLocation },
    /// The `<id>` of a declaration, written before its name: replaced when `authored`, else
    /// inserted. References are the identifiers that spell the element by its short name.
    ShortName {
        declaration: SourceLocation,
        name: SourceLocation,
        authored: bool,
        references: Box<[SourceLocation]>,
    },
}

/// The kinds of usage, by the keyword that declares them: what a view can add, and what decides
/// which definitions type a usage, for edits and completion alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum UsageKind {
    Requirement,
    Part,
    Port,
    Attribute,
    /// An interface usage, which a view adds by connecting two ports.
    Interface,
    Item,
    Occurrence,
    Action,
    State,
    Concern,
    Case,
    UseCase,
    Verification,
    Analysis,
    Connection,
    Flow,
    Allocation,
    Calculation,
    Constraint,
    View,
    Viewpoint,
    Rendering,
    Enumeration,
    Metadata,
}

/// Each usage kind's keyword, definition kind and usage kind, in one table.
const USAGE_KINDS: &[(UsageKind, &str, crate::ElementKind, crate::ElementKind)] = {
    use crate::ElementKind as K;
    use UsageKind as U;
    &[
        (
            U::Requirement,
            "requirement",
            K::RequirementDefinition,
            K::RequirementUsage,
        ),
        (U::Part, "part", K::PartDefinition, K::PartUsage),
        (U::Port, "port", K::PortDefinition, K::PortUsage),
        (
            U::Attribute,
            "attribute",
            K::AttributeDefinition,
            K::AttributeUsage,
        ),
        (
            U::Interface,
            "interface",
            K::InterfaceDefinition,
            K::InterfaceUsage,
        ),
        (U::Item, "item", K::ItemDefinition, K::ItemUsage),
        (
            U::Occurrence,
            "occurrence",
            K::OccurrenceDefinition,
            K::OccurrenceUsage,
        ),
        (U::Action, "action", K::ActionDefinition, K::ActionUsage),
        (U::State, "state", K::StateDefinition, K::StateUsage),
        (U::Concern, "concern", K::ConcernDefinition, K::ConcernUsage),
        (U::Case, "case", K::CaseDefinition, K::CaseUsage),
        (
            U::UseCase,
            "use case",
            K::UseCaseDefinition,
            K::UseCaseUsage,
        ),
        (
            U::Verification,
            "verification",
            K::VerificationCaseDefinition,
            K::VerificationCaseUsage,
        ),
        (
            U::Analysis,
            "analysis",
            K::AnalysisCaseDefinition,
            K::AnalysisCaseUsage,
        ),
        (
            U::Connection,
            "connection",
            K::ConnectionDefinition,
            K::ConnectionUsage,
        ),
        (
            U::Flow,
            "flow",
            K::FlowConnectionDefinition,
            K::FlowConnectionUsage,
        ),
        (
            U::Allocation,
            "allocation",
            K::AllocationDefinition,
            K::AllocationUsage,
        ),
        (
            U::Calculation,
            "calc",
            K::CalculationDefinition,
            K::CalculationUsage,
        ),
        (
            U::Constraint,
            "constraint",
            K::ConstraintDefinition,
            K::ConstraintUsage,
        ),
        (U::View, "view", K::ViewDefinition, K::ViewUsage),
        (
            U::Viewpoint,
            "viewpoint",
            K::ViewpointDefinition,
            K::ViewpointUsage,
        ),
        (
            U::Rendering,
            "rendering",
            K::RenderingDefinition,
            K::RenderingUsage,
        ),
        (
            U::Enumeration,
            "enum",
            K::EnumerationDefinition,
            K::EnumerationUsage,
        ),
        (
            U::Metadata,
            "metadata",
            K::MetadataDefinition,
            K::MetadataUsage,
        ),
    ]
};

impl UsageKind {
    /// The usage kind a declaration keyword declares, as written (`use  case` is two words).
    pub fn from_keyword(keyword: &str) -> Option<Self> {
        USAGE_KINDS
            .iter()
            .find(|(_, word, ..)| word.split(' ').eq(keyword.split_whitespace()))
            .map(|(kind, ..)| *kind)
    }

    fn row(
        self,
    ) -> &'static (
        UsageKind,
        &'static str,
        crate::ElementKind,
        crate::ElementKind,
    ) {
        USAGE_KINDS
            .iter()
            .find(|(kind, ..)| *kind == self)
            .expect("every usage kind has a row")
    }

    /// The keyword that declares a usage of this kind.
    pub fn keyword(self) -> &'static str {
        self.row().1
    }

    /// The element kind a usage of this kind is.
    pub fn usage_kind(self) -> crate::ElementKind {
        self.row().3
    }

    /// Whether a definition of `kind` types a usage written with this kind's keyword, and is a
    /// general a definition of this kind may specialize. A specialized definition with a keyword
    /// of its own (a `view def` is a `part def`) types usages written with that keyword instead,
    /// so it is not offered here.
    pub fn typed_by(self, kind: crate::ElementKind) -> bool {
        use crate::ElementKind as K;
        match self {
            // Attribute definitions, enumerations and KerML datatypes such as `Real`.
            Self::Attribute => matches!(
                kind,
                K::AttributeDefinition | K::EnumerationDefinition | K::DataType
            ),
            _ => kind == self.row().2,
        }
    }

    /// Whether an element of `owner` kind can own a usage of this kind.
    pub fn ownable_by(self, owner: crate::ElementKind) -> bool {
        use crate::ElementKind as K;
        let structure = matches!(
            owner,
            K::PartDefinition
                | K::PartUsage
                | K::ItemDefinition
                | K::ItemUsage
                | K::OccurrenceDefinition
                | K::OccurrenceUsage
        );
        let namespace = matches!(owner, K::Package | K::LibraryPackage);
        match self {
            Self::Port => {
                structure
                    || matches!(
                        owner,
                        K::PortDefinition
                            | K::PortUsage
                            | K::InterfaceDefinition
                            | K::InterfaceUsage
                    )
            }
            Self::Attribute => {
                namespace
                    || structure
                    || matches!(
                        owner,
                        K::AttributeDefinition
                            | K::AttributeUsage
                            | K::PortDefinition
                            | K::PortUsage
                            | K::InterfaceDefinition
                            | K::InterfaceUsage
                            | K::ConnectionDefinition
                            | K::ConnectionUsage
                            | K::RequirementDefinition
                            | K::RequirementUsage
                    )
            }
            _ => namespace || structure,
        }
    }
}

/// What kind of member an insertion declares; its spelling belongs to the materializer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewMember {
    /// A usage of this kind, named by the edit's value, typed by the spelled definition.
    Usage {
        kind: UsageKind,
        typed_by: Option<Box<str>>,
    },
    /// The two ends, spelled as references from the owner.
    Satisfy { requirement: Box<str>, by: Box<str> },
    /// The exposed element, spelled as a reference from the view.
    Expose { element: Box<str> },
    /// The two ends, spelled as feature chains from the owner.
    Connect {
        from: Box<str>,
        to: Box<str>,
        /// The interface definition, spelled from the owner, for an `interface` usage.
        interface: Option<Box<str>>,
    },
    /// A `view` named `name` unless the value names it, typed by the spelled view definition,
    /// with one `expose` and an optional `render`, each spelled from where it is declared.
    View {
        name: Box<str>,
        definition: Box<str>,
        expose: Box<str>,
        rendering: Option<Box<str>>,
    },
}

impl<D> SemanticModel<D> {
    /// Plan `target`. With `value`, also check that the value is acceptable where the model owns
    /// the rule (names); without one, only whether the target can be edited at all.
    pub(crate) fn plan_edit(
        &self,
        target: EditTarget,
        value: Option<&str>,
    ) -> Result<EditPlan, EditRefusal> {
        // An edit makes facts authoritative in source, so it needs a complete publication.
        if !self.metadata.completeness.is_complete() {
            return Err(EditRefusal::Incomplete);
        }
        match target {
            EditTarget::Name(element) => {
                let declaration = self.editable_declaration(element)?;
                let target = self
                    .declaration_target(declaration)
                    .ok_or(EditRefusal::Absent)?;
                self.rename_occurrences(target, value)
                    .map(|occurrences| EditPlan::Rename {
                        declaration: target.location,
                        occurrences,
                    })
            }
            EditTarget::ShortName(element) => {
                let declaration = self.editable_declaration(element)?;
                let short_name = match self
                    .storage
                    .declaration_facts(declaration)
                    .map(|facts| facts.short_name)
                {
                    Some(crate::lower::facts::DeclaredName::Resolved(name)) => Some(name),
                    Some(crate::lower::facts::DeclaredName::Absent) => None,
                    Some(crate::lower::facts::DeclaredName::Malformed) | None => {
                        return Err(EditRefusal::Incomplete)
                    }
                };
                // An empty value removes the short name, which needs no new name checked.
                if let Some(name) = value.filter(|name| !name.is_empty()) {
                    self.check_new_name(declaration, name)?;
                }
                let name = self
                    .declaration_target(declaration)
                    .ok_or(EditRefusal::Absent)?
                    .location;
                // References spelled with the short name follow it; by name, they are unaffected.
                let references = match short_name {
                    Some(short_name) => self
                        .references_spelled(declaration, short_name)
                        .ok_or(EditRefusal::Incomplete)?,
                    None => Box::default(),
                };
                Ok(EditPlan::ShortName {
                    declaration: self
                        .declaration_extent(declaration)
                        .ok_or(EditRefusal::Incomplete)?,
                    name,
                    authored: short_name.is_some(),
                    references,
                })
            }
            EditTarget::AddRequirement { view } => {
                let crate::QueryAnswer::Resolved(exposed) = self.view_exposed_elements(view).answer
                else {
                    return Err(EditRefusal::Unresolved);
                };
                let owner = match exposed.namespaces.as_ref() {
                    [] => return Err(EditRefusal::Absent),
                    [owner] => self.editable_declaration(*owner)?,
                    _ => return Err(EditRefusal::Ambiguous),
                };
                if let Some(name) = value {
                    self.check_name_in(Some(owner), name, None)?;
                }
                Ok(EditPlan::InsertMember {
                    owner: self
                        .declaration_extent(owner)
                        .ok_or(EditRefusal::Incomplete)?,
                    member: NewMember::Usage {
                        kind: UsageKind::Requirement,
                        typed_by: None,
                    },
                    created: self.created_name(owner, value),
                })
            }
            EditTarget::AddUsage {
                owner,
                kind,
                typed_by,
            } => {
                let owner = self.editable_declaration(owner)?;
                let owner_kind = self
                    .storage
                    .declaration(owner)
                    .map(|declaration| crate::model::element_kind::element_kind(declaration.kind))
                    .ok_or(EditRefusal::Unresolved)?;
                if !kind.ownable_by(owner_kind) {
                    return Err(EditRefusal::NotOwnable);
                }
                if let Some(name) = value {
                    self.check_name_in(Some(owner), name, None)?;
                }
                Ok(EditPlan::InsertMember {
                    owner: self
                        .declaration_extent(owner)
                        .ok_or(EditRefusal::Incomplete)?,
                    member: NewMember::Usage {
                        kind,
                        typed_by: typed_by
                            .map(|definition| {
                                let definition = self
                                    .single_declaration::<()>(definition)
                                    .map_err(|_| EditRefusal::Unresolved)?;
                                let definition_kind = self
                                    .storage
                                    .declaration(definition)
                                    .map(|declaration| {
                                        crate::model::element_kind::element_kind(declaration.kind)
                                    })
                                    .ok_or(EditRefusal::Unresolved)?;
                                if !kind.typed_by(definition_kind) {
                                    return Err(EditRefusal::WrongType);
                                }
                                self.reference_spelling(owner, definition)
                                    .ok_or(EditRefusal::Ambiguous)
                            })
                            .transpose()?,
                    },
                    created: self.created_name(owner, value),
                })
            }
            EditTarget::AddSatisfy { requirement, by } => {
                let ends = [requirement, by].map(|end| {
                    self.single_declaration::<()>(end)
                        .map_err(|_| EditRefusal::Unresolved)
                });
                let [requirement, by] = [ends[0].clone()?, ends[1].clone()?];
                let kind = |id| {
                    self.storage
                        .declaration(id)
                        .map(|declaration| declaration.kind)
                };
                let is_requirement = |kind| {
                    matches!(
                        kind,
                        DeclarationKind::RequirementDefinition
                            | DeclarationKind::RequirementUsage
                            | DeclarationKind::ObjectiveRequirement
                    )
                };
                if !kind(requirement).is_some_and(is_requirement)
                    || !kind(by).is_some_and(crate::resolve::is_feature_declaration)
                {
                    return Err(EditRefusal::WrongEnd);
                }
                let owner = self
                    .nearest_common_owner(requirement, by)
                    .ok_or(EditRefusal::Absent)?;
                let owner = self
                    .editable_declaration(self.symbol_id(owner).ok_or(EditRefusal::Unresolved)?)?;
                Ok(EditPlan::InsertMember {
                    owner: self
                        .declaration_extent(owner)
                        .ok_or(EditRefusal::Incomplete)?,
                    member: NewMember::Satisfy {
                        requirement: self
                            .reference_spelling(owner, requirement)
                            .ok_or(EditRefusal::Ambiguous)?,
                        by: self
                            .reference_spelling(owner, by)
                            .ok_or(EditRefusal::Ambiguous)?,
                    },
                    created: None,
                })
            }
            EditTarget::Connect {
                from,
                to,
                interface,
            } => {
                let from_path = self.connectable_path(&from)?;
                let to_path = self.connectable_path(&to)?;
                // An interface connects ports only.
                let is_port = |path: &[DeclarationId]| {
                    path.last()
                        .and_then(|end| self.storage.declaration(*end))
                        .is_some_and(|end| end.kind == DeclarationKind::PortUsage)
                };
                if interface.is_some() && !(is_port(&from_path) && is_port(&to_path)) {
                    return Err(EditRefusal::NotConnectable);
                }
                let shared = from
                    .iter()
                    .zip(to.iter())
                    .take_while(|(left, right)| left == right)
                    .count();
                if shared == from.len() || shared == to.len() {
                    return Err(EditRefusal::NotConnectable);
                }
                // Within a shared context, each end is a feature chain from it; with none, the
                // connection goes in the nearest namespace owning both roots.
                let (owner, from, to) = match shared {
                    0 => {
                        let owner = self
                            .nearest_common_owner(from_path[0], to_path[0])
                            .ok_or(EditRefusal::Absent)?;
                        let spell = |path: &[DeclarationId]| {
                            let root = self.reference_spelling(owner, path[0])?;
                            let rest = self.feature_chain(&path[1..])?;
                            Some(if rest.is_empty() {
                                root
                            } else {
                                format!("{root}.{rest}").into_boxed_str()
                            })
                        };
                        (
                            owner,
                            spell(&from_path).ok_or(EditRefusal::Ambiguous)?,
                            spell(&to_path).ok_or(EditRefusal::Ambiguous)?,
                        )
                    }
                    shared => (
                        from_path[shared - 1],
                        self.feature_chain(&from_path[shared..])
                            .ok_or(EditRefusal::Ambiguous)?,
                        self.feature_chain(&to_path[shared..])
                            .ok_or(EditRefusal::Ambiguous)?,
                    ),
                };
                let owner = self
                    .editable_declaration(self.symbol_id(owner).ok_or(EditRefusal::Unresolved)?)?;
                Ok(EditPlan::InsertMember {
                    owner: self
                        .declaration_extent(owner)
                        .ok_or(EditRefusal::Incomplete)?,
                    member: NewMember::Connect {
                        from,
                        to,
                        interface: interface
                            .map(|definition| {
                                let definition = self
                                    .single_declaration::<()>(definition)
                                    .map_err(|_| EditRefusal::Unresolved)?;
                                let kind = self
                                    .storage
                                    .declaration(definition)
                                    .map(|declaration| {
                                        crate::model::element_kind::element_kind(declaration.kind)
                                    })
                                    .ok_or(EditRefusal::Unresolved)?;
                                if !UsageKind::Interface.typed_by(kind) {
                                    return Err(EditRefusal::WrongType);
                                }
                                self.reference_spelling(owner, definition)
                                    .ok_or(EditRefusal::Ambiguous)
                            })
                            .transpose()?,
                    },
                    created: None,
                })
            }
            EditTarget::AddExpose { view, element } => {
                let view_declaration = self.editable_declaration(view)?;
                let element_declaration = self
                    .single_declaration::<()>(element)
                    .map_err(|_| EditRefusal::Unresolved)?;
                let crate::QueryAnswer::Resolved(exposed) = self.view_exposed_elements(view).answer
                else {
                    return Err(EditRefusal::Unresolved);
                };
                if exposed.elements.contains(&element) {
                    return Err(EditRefusal::AlreadyExposed);
                }
                match self.view_selection(view, element).answer {
                    crate::QueryAnswer::Resolved(selection) => match selection.outcome {
                        crate::ViewSelectionOutcome::Included => {}
                        crate::ViewSelectionOutcome::Excluded => return Err(EditRefusal::Filtered),
                        crate::ViewSelectionOutcome::Indeterminate(_) => {
                            return Err(EditRefusal::Incomplete)
                        }
                    },
                    _ => return Err(EditRefusal::Incomplete),
                }
                Ok(EditPlan::InsertMember {
                    owner: self
                        .declaration_extent(view_declaration)
                        .ok_or(EditRefusal::Incomplete)?,
                    member: NewMember::Expose {
                        element: self
                            .reference_spelling(view_declaration, element_declaration)
                            .ok_or(EditRefusal::Ambiguous)?,
                    },
                    created: None,
                })
            }
            EditTarget::Delete(element) => {
                let declaration = self.editable_declaration(element)?;
                let extent = self
                    .declaration_extent(declaration)
                    .ok_or(EditRefusal::Absent)?;
                let mut pending = vec![declaration];
                let mut outside = Vec::new();
                while let Some(id) = pending.pop() {
                    pending.extend_from_slice(self.child_declarations(id));
                    let Some(symbol) = self.symbol_id(id) else {
                        continue;
                    };
                    match self.references(symbol, false).answer {
                        crate::QueryAnswer::Resolved(references) => outside.extend(
                            references
                                .iter()
                                .filter(|reference| {
                                    reference.document != extent.document
                                        || reference.range.start < extent.range.start
                                        || reference.range.end > extent.range.end
                                })
                                .copied(),
                        ),
                        _ => return Err(EditRefusal::Incomplete),
                    }
                }
                if !outside.is_empty() {
                    outside.sort_by_key(|location| (location.document, location.range.start));
                    outside.dedup();
                    return Err(EditRefusal::Referenced(outside.into_boxed_slice()));
                }
                Ok(EditPlan::DeleteDeclaration {
                    declaration: extent,
                })
            }
            EditTarget::Documentation(element) => {
                let declaration = self.editable_declaration(element)?;
                let mut blocks = self
                    .documentation(declaration)
                    .into_vec()
                    .into_iter()
                    .filter(|entry| entry.form == AnnotationForm::Documentation);
                let block = blocks.next().ok_or(EditRefusal::Absent)?;
                if blocks.next().is_some() {
                    return Err(EditRefusal::Ambiguous);
                }
                Ok(EditPlan::DocumentationBody {
                    body: block.body_source.ok_or(EditRefusal::Incomplete)?,
                })
            }
            EditTarget::AddView { subject, view } => self.plan_add_view(subject, view, value),
            EditTarget::FeatureValue { owner, feature } => {
                let owner = self.editable_declaration(owner)?;
                let declaration = self.editable_declaration(feature)?;
                if self.storage.declaration(declaration).and_then(|d| d.owner) != Some(owner) {
                    return Err(EditRefusal::NotAuthored);
                }
                if !self
                    .authored_value(declaration)
                    .is_some_and(|value| value.has_operator)
                {
                    return Err(EditRefusal::Absent);
                }
                let expression = self
                    .value_expression(declaration)
                    .and_then(|expression| self.source_location(expression))
                    .ok_or(EditRefusal::Incomplete)?;
                Ok(EditPlan::Expression { expression })
            }
        }
    }

    /// The whole authored declaration, header and body.
    fn declaration_extent(&self, id: DeclarationId) -> Option<SourceLocation> {
        let declaration = self.storage.declaration(id)?;
        Some(SourceLocation {
            document: self.document_handle(declaration.document)?,
            range: crate::model::span::document_range(
                &self.storage,
                declaration.document,
                &declaration.span,
            )
            .ok()?,
            role: OccurrenceRole::Declaration,
        })
    }

    /// The one workspace declaration `element` names.
    fn editable_declaration(&self, element: SymbolId) -> Result<DeclarationId, EditRefusal> {
        let declaration = self
            .single_declaration::<()>(element)
            .map_err(|_| EditRefusal::Unresolved)?;
        let document = self
            .storage
            .declaration(declaration)
            .and_then(|declaration| self.storage.document(declaration.document))
            .ok_or(EditRefusal::Unresolved)?;
        match document.role {
            SourceRole::Workspace => Ok(declaration),
            SourceRole::StandardLibrary | SourceRole::Library | SourceRole::External => {
                Err(EditRefusal::Library)
            }
        }
    }

    /// The declarations along an occurrence path whose last element is a port or part usage, the
    /// features a connection can join.
    pub(crate) fn connectable_path(
        &self,
        path: &[SymbolId],
    ) -> Result<Vec<DeclarationId>, EditRefusal> {
        let declarations = path
            .iter()
            .map(|symbol| {
                self.single_declaration::<()>(*symbol)
                    .map_err(|_| EditRefusal::Unresolved)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let end = declarations
            .last()
            .and_then(|end| self.storage.declaration(*end))
            .map(|end| crate::model::element_kind::element_kind(end.kind))
            .ok_or(EditRefusal::Unresolved)?;
        if matches!(
            end,
            crate::ElementKind::PortUsage | crate::ElementKind::PartUsage
        ) {
            Ok(declarations)
        } else {
            Err(EditRefusal::NotConnectable)
        }
    }

    /// The `.`-joined escaped names of a feature chain.
    fn feature_chain(&self, features: &[DeclarationId]) -> Option<Box<str>> {
        Some(
            features
                .iter()
                .map(|feature| self.escaped_name(*feature))
                .collect::<Option<Vec<_>>>()?
                .join(".")
                .into_boxed_str(),
        )
    }

    /// The named definitions a usage of `kind` may be typed by, in the workspace and its
    /// libraries, ordered by qualified name.
    pub(crate) fn usage_types(&self, kind: UsageKind) -> Box<[SymbolId]> {
        let mut types = self
            .storage
            .declarations
            .iter()
            .enumerate()
            .filter(|(_, declaration)| {
                declaration.name.resolved().is_some()
                    && kind.typed_by(crate::model::element_kind::element_kind(declaration.kind))
            })
            .filter_map(|(index, _)| self.symbol_id(DeclarationId::from_index(index).ok()?))
            .filter_map(|symbol| Some((self.symbol_qualified_name(symbol)?, symbol)))
            .collect::<Vec<_>>();
        types.sort();
        types.dedup_by(|left, right| left.0 == right.0);
        types.into_iter().map(|(_, symbol)| symbol).collect()
    }

    /// The qualified name a member called `name` of `owner` has, in the form views carry.
    fn created_name(&self, owner: DeclarationId, name: Option<&str>) -> Option<Box<str>> {
        let owner = self.symbol_qualified_name(self.symbol_id(owner)?)?;
        name.map(|name| format!("{owner}::{name}").into_boxed_str())
    }

    /// The innermost namespace that owns both `left` and `right`, neither of them itself.
    fn nearest_common_owner(
        &self,
        left: DeclarationId,
        right: DeclarationId,
    ) -> Option<DeclarationId> {
        let owners = |id: DeclarationId| {
            std::iter::successors(
                self.storage.declaration(id).and_then(|d| d.owner),
                |owner| self.storage.declaration(*owner).and_then(|d| d.owner),
            )
        };
        owners(left).find(|owner| owners(right).any(|other| other == *owner))
    }

    /// How a reference written in the body of `at` spells `end`: its qualified name relative to
    /// the innermost namespace enclosing `at` that also owns `end`, provided name resolution from
    /// `at` (owned, inherited and imported names alike) finds `end` and nothing else by it; else
    /// its full qualified name.
    fn reference_spelling(&self, at: DeclarationId, end: DeclarationId) -> Option<Box<str>> {
        let owner_of = |id: DeclarationId| self.storage.declaration(id).and_then(|d| d.owner);
        let qualified = self.normative_qualified_name(end, 0)?;
        let ancestors =
            std::iter::successors(owner_of(end), |id| owner_of(*id)).collect::<Vec<_>>();
        for scope in std::iter::successors(Some(at), |scope| owner_of(*scope)) {
            if !ancestors.contains(&scope) {
                continue;
            }
            let prefix = self.normative_qualified_name(scope, 0)?;
            let Some(relative) = qualified.strip_prefix(&format!("{prefix}::")) else {
                continue;
            };
            if self
                .resolve_qualifier_scopes(Some(at), relative)
                .is_ok_and(|found| found == [end])
            {
                return Some(relative.into());
            }
        }
        Some(qualified.into_boxed_str())
    }

    /// Whether `id` may be called `name`: a valid identifier no other member of its namespace
    /// is already called, by name or by short name.
    fn check_new_name(&self, id: DeclarationId, name: &str) -> Result<(), EditRefusal> {
        let declaration = self
            .storage
            .declaration(id)
            .ok_or(EditRefusal::Incomplete)?;
        self.check_name_in(declaration.owner, name, Some(id))
    }

    /// Whether a member of `owner` other than `except` may be called `name`.
    fn check_name_in(
        &self,
        owner: Option<DeclarationId>,
        name: &str,
        except: Option<DeclarationId>,
    ) -> Result<(), EditRefusal> {
        if !crate::diagnose::valid_identifier(name) {
            return Err(EditRefusal::InvalidName);
        }
        let Some(symbol) = self.storage.symbols.find(name) else {
            return Ok(());
        };
        let mut collisions = self
            .direct_names
            .candidates(owner, symbol)
            .iter()
            .filter(|candidate| Some(**candidate) != except)
            .filter_map(|candidate| self.declaration_target(*candidate))
            .collect::<Vec<_>>();
        collisions.sort_by(|left, right| self.target_order(left, right));
        if collisions.is_empty() {
            Ok(())
        } else {
            Err(EditRefusal::Collision(collisions.into_boxed_slice()))
        }
    }

    /// Every occurrence a rename of `target` to `new_name` changes, in location order.
    pub(crate) fn rename_occurrences(
        &self,
        target: NavigationTarget,
        new_name: Option<&str>,
    ) -> Result<Box<[SourceLocation]>, EditRefusal> {
        if let Some(name) = new_name {
            let id = self
                .declaration_of(target.symbol)
                .ok_or(EditRefusal::Incomplete)?;
            self.check_new_name(id, name)?;
        }
        match self.references(target.symbol, true).answer {
            crate::QueryAnswer::Resolved(occurrences) => {
                debug_assert!(occurrences
                    .iter()
                    .any(|location| location.role == OccurrenceRole::Declaration));
                Ok(occurrences)
            }
            _ => Err(EditRefusal::Incomplete),
        }
    }
}
