# META
~~~ini
description=A matrix that omits its relationship and row orientation choices is explicitly unsupported
type=generate
libraries=standard-and-spec42-view-renderings
plugin=native:diagram
viewKind=grid-view
viewDocument=diagram_rendering_matrix_unsupported.md
viewQualifiedName=Trace::selected
~~~
# SOURCE
~~~sysml
package Trace {
    private import StandardViewDefinitions::*;
    private import Spec42ViewRenderings::*;
    requirement systemNeed;
    rendering openMatrix :> asRelationshipMatrix;
    view selected : GridView {
        expose systemNeed;
        render openMatrix;
    }
}
~~~
# DIAGNOSTICS
~~~sexpr
(fixture-diagnostics
  (document "memory://snapshot/diagram_rendering_matrix_unsupported.md"
    (diagnostics
    )
  )
)
~~~
# SMG
~~~sexpr
(semantic-model
  (publication (phase resolved) (completeness complete) (has-evaluation true) (source-digest "blake3:a0502a48984aea9c4632ec90eb59f5dcf06e0ab630f127d4ae78bcc6aada89e3") (admitted (standard-library 94) (library 1)))
  (declarations
    (declaration (id (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace"))) (kind package) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (path (named (kind package) (name "Trace")) (anonymous (kind import) (ordinal 0))))) (kind import) (membership (kind import) (visibility private)) (authored (membership (kind import) (visibility private)) (relationships (namespaceImport (reference "StandardViewDefinitions") (import (shape namespace) (recursive false))))))
    (declaration (id (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (path (named (kind package) (name "Trace")) (anonymous (kind import) (ordinal 1))))) (kind import) (membership (kind import) (visibility private)) (authored (membership (kind import) (visibility private)) (relationships (namespaceImport (reference "Spec42ViewRenderings") (import (shape namespace) (recursive false))))))
    (declaration (id (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::openMatrix"))) (kind rendering) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (subsetting (reference "asRelationshipMatrix")))))
    (declaration (id (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::selected"))) (kind view) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "GridView")))))
    (declaration (id (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (path (named (kind package) (name "Trace")) (named (kind view) (name "selected")) (anonymous (kind expose) (ordinal 0))))) (kind expose) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (viewExpose (reference "systemNeed")))))
    (declaration (id (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (path (named (kind package) (name "Trace")) (named (kind view) (name "selected")) (anonymous (kind rendering) (ordinal 0))))) (kind rendering) (membership (kind feature) (visibility default) (role view-rendering)) (authored (membership (kind feature) (visibility default) (role view-rendering)) (relationships (subsetting (reference "openMatrix")))))
    (declaration (id (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::systemNeed"))) (kind requirement) (membership (kind feature) (visibility default)))
  )
  (references
    (reference (id (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (path (named (kind package) (name "Trace")) (anonymous (kind import) (ordinal 0))))) (kind namespaceImport) (ordinal 0))
      (authored-target "StandardViewDefinitions")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions")))))
    (reference (id (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (path (named (kind package) (name "Trace")) (anonymous (kind import) (ordinal 1))))) (kind namespaceImport) (ordinal 0))
      (authored-target "Spec42ViewRenderings")
      (outcome (status resolved) (target (node (document "memory://snapshot/spec42.library/Spec42ViewRenderings.sysml") (qualified-name "Spec42ViewRenderings")))))
    (reference (id (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::openMatrix"))) (kind subsetting) (ordinal 0))
      (authored-target "asRelationshipMatrix")
      (outcome (status resolved) (target (node (document "memory://snapshot/spec42.library/Spec42ViewRenderings.sysml") (qualified-name "Spec42ViewRenderings::asRelationshipMatrix")))))
    (reference (id (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::selected"))) (kind featureTyping) (ordinal 0))
      (authored-target "GridView")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GridView")))))
    (reference (id (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (path (named (kind package) (name "Trace")) (named (kind view) (name "selected")) (anonymous (kind rendering) (ordinal 0))))) (kind subsetting) (ordinal 0))
      (authored-target "openMatrix")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::openMatrix")))))
    (reference (id (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (path (named (kind package) (name "Trace")) (named (kind view) (name "selected")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0))
      (authored-target "systemNeed")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::systemNeed")))))
  )
  (relationships
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::openMatrix"))) (target (node (document "memory://snapshot/spec42.library/Spec42ViewRenderings.sysml") (qualified-name "Spec42ViewRenderings::asRelationshipMatrix"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::openMatrix"))) (kind subsetting) (ordinal 0)))
    (relationship (kind typing) (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::selected"))) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GridView"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::selected"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (path (named (kind package) (name "Trace")) (named (kind view) (name "selected")) (anonymous (kind rendering) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::openMatrix"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (path (named (kind package) (name "Trace")) (named (kind view) (name "selected")) (anonymous (kind rendering) (ordinal 0))))) (kind subsetting) (ordinal 0)))
    (relationship (kind viewExpose) (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (path (named (kind package) (name "Trace")) (named (kind view) (name "selected")) (anonymous (kind expose) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::systemNeed"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (path (named (kind package) (name "Trace")) (named (kind view) (name "selected")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0)))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::openMatrix"))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::renderings"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::selected"))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::views"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (path (named (kind package) (name "Trace")) (named (kind view) (name "selected")) (anonymous (kind rendering) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (path (named (kind package) (name "Trace")) (named (kind view) (name "selected")) (anonymous (kind expose) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::selected"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (path (named (kind package) (name "Trace")) (named (kind view) (name "selected")) (anonymous (kind rendering) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::selected"))) (provenance implied))
    (relationship (kind redefinition) (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (path (named (kind package) (name "Trace")) (named (kind view) (name "selected")) (anonymous (kind rendering) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::View::viewRendering"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (path (named (kind package) (name "Trace")) (named (kind view) (name "selected")) (anonymous (kind rendering) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::renderings"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::systemNeed"))) (target (node (document "memory://snapshot/sysml.library/requirements.md") (qualified-name "Requirements::requirementChecks"))) (provenance implied))
  )
  (evaluation
  )
)
~~~
# TYPES
~~~sexpr
(types
    (declaration (id (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::openMatrix")))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (source inherited) (from (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::items"))))
      (effective-type (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (source inherited) (from (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::objects"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (source inherited) (from (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts"))))
      (effective-type (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::Rendering")) (source inherited) (from (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::renderings"))))
      (supertype (node (document "memory://snapshot/spec42.library/Spec42ViewRenderings.sysml") (qualified-name "Spec42ViewRenderings::asRelationshipMatrix")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::items")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::objects")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::Rendering")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::renderings")) (scopes any feature))
      (subtype (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (path (named (kind package) (name "Trace")) (named (kind view) (name "selected")) (anonymous (kind rendering) (ordinal 0)))) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::selected")))
      (type (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GridView")) (provenance authored))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (source inherited) (from (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::items"))))
      (effective-type (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (source inherited) (from (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::objects"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (source inherited) (from (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts"))))
      (effective-type (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GridView")) (source direct))
      (effective-type (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::View")) (source inherited) (from (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::views"))))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::items")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::objects")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GridView")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::View")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::views")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (path (named (kind package) (name "Trace")) (named (kind view) (name "selected")) (anonymous (kind expose) (ordinal 0)))))
      (featured-by (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::selected")))
    )
    (declaration (id (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (path (named (kind package) (name "Trace")) (named (kind view) (name "selected")) (anonymous (kind rendering) (ordinal 0)))))
      (featured-by (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::selected")))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (source inherited) (from (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::items"))))
      (effective-type (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (source inherited) (from (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::objects"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (source inherited) (from (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts"))))
      (effective-type (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::Rendering")) (source inherited) (from (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::View::viewRendering"))))
      (effective-type (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::Rendering")) (source inherited) (from (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::renderings"))))
      (supertype (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::openMatrix")) (scopes any feature))
      (supertype (node (document "memory://snapshot/spec42.library/Spec42ViewRenderings.sysml") (qualified-name "Spec42ViewRenderings::asRelationshipMatrix")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::items")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::objects")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::Rendering")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::View::viewRendering")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::renderings")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::systemNeed")))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/constraints.md") (qualified-name "Constraints::ConstraintCheck")) (source inherited) (from (node (document "memory://snapshot/sysml.library/constraints.md") (qualified-name "Constraints::constraintChecks"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::BooleanEvaluation")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::booleanEvaluations"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Evaluation")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::evaluations"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::performances"))))
      (effective-type (node (document "memory://snapshot/sysml.library/requirements.md") (qualified-name "Requirements::RequirementCheck")) (source inherited) (from (node (document "memory://snapshot/sysml.library/requirements.md") (qualified-name "Requirements::requirementChecks"))))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/constraints.md") (qualified-name "Constraints::ConstraintCheck")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/constraints.md") (qualified-name "Constraints::constraintChecks")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::BooleanEvaluation")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Evaluation")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::booleanEvaluations")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::evaluations")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::performances")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/requirements.md") (qualified-name "Requirements::RequirementCheck")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/requirements.md") (qualified-name "Requirements::RequirementConstraintCheck")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/requirements.md") (qualified-name "Requirements::requirementChecks")) (scopes any feature))
    )
)
~~~
# NAVIGATION
~~~sexpr
(navigation
  (query (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (range (start 1 19) (end 1 45)) (probe (position 1 19))
    (reference (id (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (path (named (kind package) (name "Trace")) (anonymous (kind import) (ordinal 0))))) (kind namespaceImport) (ordinal 0) (authored-target "StandardViewDefinitions")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions")))))
    )
  )
  (query (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (range (start 2 19) (end 2 42)) (probe (position 2 19))
    (reference (id (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (path (named (kind package) (name "Trace")) (anonymous (kind import) (ordinal 1))))) (kind namespaceImport) (ordinal 0) (authored-target "Spec42ViewRenderings")
      (outcome (status resolved) (target (node (document "memory://snapshot/spec42.library/Spec42ViewRenderings.sysml") (qualified-name "Spec42ViewRenderings")))))
    )
  )
  (query (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (range (start 4 28) (end 4 48)) (probe (position 4 28))
    (reference (id (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::openMatrix"))) (kind subsetting) (ordinal 0) (authored-target "asRelationshipMatrix")
      (outcome (status resolved) (target (node (document "memory://snapshot/spec42.library/Spec42ViewRenderings.sysml") (qualified-name "Spec42ViewRenderings::asRelationshipMatrix")))))
    )
  )
  (query (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (range (start 5 20) (end 5 28)) (probe (position 5 20))
    (reference (id (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::selected"))) (kind featureTyping) (ordinal 0) (authored-target "GridView")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GridView")))))
    )
  )
  (query (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (range (start 7 15) (end 7 25)) (probe (position 7 15))
    (reference (id (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (path (named (kind package) (name "Trace")) (named (kind view) (name "selected")) (anonymous (kind rendering) (ordinal 0))))) (kind subsetting) (ordinal 0) (authored-target "openMatrix")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::openMatrix")))))
    )
  )
  (query (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (range (start 6 15) (end 6 25)) (probe (position 6 15))
    (reference (id (source (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (path (named (kind package) (name "Trace")) (named (kind view) (name "selected")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0) (authored-target "systemNeed")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_rendering_matrix_unsupported.md") (qualified-name "Trace::systemNeed")))))
    )
  )
)
~~~
# GENERATED
## diagram.json
~~~json
{
  "schemaVersion": 15,
  "modelDigest": "blake3:6c73626f6eab09c7cc118f233fa20f2b1431fccc77c89b9b19bf0015e3c85ea7",
  "documents": [
    {
      "uri": "memory://snapshot/diagram_rendering_matrix_unsupported.md",
      "sourceDomain": "workspace"
    }
  ],
  "sources": [
    {
      "document": 0,
      "range": [
        3,
        16,
        3,
        26
      ]
    },
    {
      "document": 0,
      "range": [
        5,
        9,
        5,
        17
      ]
    }
  ],
  "references": [
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Trace::openMatrix"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Trace::selected"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Trace::systemNeed"
    }
  ],
  "selectedView": {
    "reference": 1,
    "kind": "grid-view",
    "name": "selected",
    "source": 1
  },
  "rendering": {
    "kind": "relationship-matrix",
    "status": "unsupported",
    "target": 0
  },
  "completeness": {
    "status": "incomplete",
    "reasons": [
      {
        "code": "view-rendering-unsupported"
      }
    ]
  },
  "projection": {
    "edges": [],
    "exposedRoots": [
      0
    ],
    "kind": "grid-view",
    "metadata": {
      "cells": [],
      "columns": [],
      "layout": "element-table",
      "rows": [
        0
      ]
    },
    "nodes": [
      {
        "compartments": [],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "RequirementUsage",
        "multiplicity": null,
        "name": "systemNeed",
        "notationRole": "usage",
        "owner": null,
        "presentationKey": "p:1a3c50b98858f69358ebe6b71c64a93827bcd72e143ff74f9b349212d7fce804",
        "reference": 2,
        "source": 0,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "absent"
        }
      }
    ],
    "relationships": [],
    "scene": {
      "kind": "grid"
    }
  }
}

~~~
