# META
~~~ini
description=An inherited rendering specialization selects the supported interconnection notation
type=generate
libraries=standard
plugin=native:diagram
viewKind=interconnection-view
viewDocument=diagram_rendering_inherited.md
viewQualifiedName=Renderings::selected
~~~
# SOURCE
~~~sysml
package Renderings {
    private import StandardViewDefinitions::*;
    rendering wiring :> Views::asInterconnectionDiagram;
    view def WiringView :> InterconnectionView { render wiring; }
    part assembly;
    view selected : WiringView { expose assembly; }
}
~~~
# DIAGNOSTICS
~~~sexpr
(fixture-diagnostics
  (document "memory://snapshot/diagram_rendering_inherited.md"
    (diagnostics
    )
  )
)
~~~
# SMG
~~~sexpr
(semantic-model
  (publication (phase resolved) (completeness complete) (has-evaluation true) (source-digest "blake3:92161aa6cf7237a255f9edbf780db74941fab68038df14551d62b8bbdadc83f0") (admitted (standard-library 94)))
  (declarations
    (declaration (id (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings"))) (kind package) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_rendering_inherited.md") (path (named (kind package) (name "Renderings")) (anonymous (kind import) (ordinal 0))))) (kind import) (membership (kind import) (visibility private)) (authored (membership (kind import) (visibility private)) (relationships (namespaceImport (reference "StandardViewDefinitions") (import (shape namespace) (recursive false))))))
    (declaration (id (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::WiringView"))) (kind view-def) (membership (kind owning) (visibility default)) (authored (membership (kind owning) (visibility default)) (relationships (specialization (reference "InterconnectionView")))))
    (declaration (id (node (document "memory://snapshot/diagram_rendering_inherited.md") (path (named (kind package) (name "Renderings")) (named (kind view-def) (name "WiringView")) (anonymous (kind rendering) (ordinal 0))))) (kind rendering) (membership (kind feature) (visibility default) (role view-rendering)) (authored (membership (kind feature) (visibility default) (role view-rendering)) (relationships (subsetting (reference "wiring")))))
    (declaration (id (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::assembly"))) (kind part) (membership (kind feature) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::selected"))) (kind view) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "WiringView")))))
    (declaration (id (node (document "memory://snapshot/diagram_rendering_inherited.md") (path (named (kind package) (name "Renderings")) (named (kind view) (name "selected")) (anonymous (kind expose) (ordinal 0))))) (kind expose) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (viewExpose (reference "assembly")))))
    (declaration (id (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::wiring"))) (kind rendering) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (subsetting (reference "Views::asInterconnectionDiagram")))))
  )
  (references
    (reference (id (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (path (named (kind package) (name "Renderings")) (anonymous (kind import) (ordinal 0))))) (kind namespaceImport) (ordinal 0))
      (authored-target "StandardViewDefinitions")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions")))))
    (reference (id (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::WiringView"))) (kind specialization) (ordinal 0))
      (authored-target "InterconnectionView")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::InterconnectionView")))))
    (reference (id (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (path (named (kind package) (name "Renderings")) (named (kind view-def) (name "WiringView")) (anonymous (kind rendering) (ordinal 0))))) (kind subsetting) (ordinal 0))
      (authored-target "wiring")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::wiring")))))
    (reference (id (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::selected"))) (kind featureTyping) (ordinal 0))
      (authored-target "WiringView")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::WiringView")))))
    (reference (id (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (path (named (kind package) (name "Renderings")) (named (kind view) (name "selected")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0))
      (authored-target "assembly")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::assembly")))))
    (reference (id (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::wiring"))) (kind subsetting) (ordinal 0))
      (authored-target "Views::asInterconnectionDiagram")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::asInterconnectionDiagram")))))
  )
  (relationships
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::WiringView"))) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::InterconnectionView"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::WiringView"))) (kind specialization) (ordinal 0)))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (path (named (kind package) (name "Renderings")) (named (kind view-def) (name "WiringView")) (anonymous (kind rendering) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::wiring"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (path (named (kind package) (name "Renderings")) (named (kind view-def) (name "WiringView")) (anonymous (kind rendering) (ordinal 0))))) (kind subsetting) (ordinal 0)))
    (relationship (kind typing) (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::selected"))) (target (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::WiringView"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::selected"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind viewExpose) (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (path (named (kind package) (name "Renderings")) (named (kind view) (name "selected")) (anonymous (kind expose) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::assembly"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (path (named (kind package) (name "Renderings")) (named (kind view) (name "selected")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0)))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::wiring"))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::asInterconnectionDiagram"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::wiring"))) (kind subsetting) (ordinal 0)))
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::WiringView"))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::View"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (path (named (kind package) (name "Renderings")) (named (kind view-def) (name "WiringView")) (anonymous (kind rendering) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (path (named (kind package) (name "Renderings")) (named (kind view-def) (name "WiringView")) (anonymous (kind rendering) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::WiringView"))) (provenance implied))
    (relationship (kind redefinition) (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (path (named (kind package) (name "Renderings")) (named (kind view-def) (name "WiringView")) (anonymous (kind rendering) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::View::viewRendering"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (path (named (kind package) (name "Renderings")) (named (kind view-def) (name "WiringView")) (anonymous (kind rendering) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::renderings"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::assembly"))) (target (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::selected"))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::views"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (path (named (kind package) (name "Renderings")) (named (kind view) (name "selected")) (anonymous (kind expose) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::selected"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::wiring"))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::renderings"))) (provenance implied))
  )
  (evaluation
  )
)
~~~
# TYPES
~~~sexpr
(types
    (declaration (id (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::WiringView")))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::InterconnectionView")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::View")) (scopes any subclassification))
      (subtype (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::selected")) (scopes any))
    )
    (declaration (id (node (document "memory://snapshot/diagram_rendering_inherited.md") (path (named (kind package) (name "Renderings")) (named (kind view-def) (name "WiringView")) (anonymous (kind rendering) (ordinal 0)))))
      (featured-by (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::WiringView")))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (source inherited) (from (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::items"))))
      (effective-type (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (source inherited) (from (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::objects"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (source inherited) (from (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts"))))
      (effective-type (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::GraphicalRendering")) (source inherited) (from (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::asInterconnectionDiagram"))))
      (effective-type (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::Rendering")) (source inherited) (from (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::View::viewRendering"))))
      (effective-type (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::Rendering")) (source inherited) (from (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::renderings"))))
      (supertype (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::wiring")) (scopes any feature))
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
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::GraphicalRendering")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::Rendering")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::View::viewRendering")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::asInterconnectionDiagram")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::renderings")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::assembly")))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (source inherited) (from (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::items"))))
      (effective-type (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (source inherited) (from (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::objects"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (source inherited) (from (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts"))))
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
    )
    (declaration (id (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::selected")))
      (type (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::WiringView")) (provenance authored))
      (effective-type (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::WiringView")) (source direct))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (source inherited) (from (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::items"))))
      (effective-type (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (source inherited) (from (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::objects"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (source inherited) (from (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts"))))
      (effective-type (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::View")) (source inherited) (from (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::views"))))
      (supertype (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::WiringView")) (scopes any))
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
      (supertype (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::InterconnectionView")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::View")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::views")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_rendering_inherited.md") (path (named (kind package) (name "Renderings")) (named (kind view) (name "selected")) (anonymous (kind expose) (ordinal 0)))))
      (featured-by (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::selected")))
    )
    (declaration (id (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::wiring")))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (source inherited) (from (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::items"))))
      (effective-type (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (source inherited) (from (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::objects"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (source inherited) (from (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts"))))
      (effective-type (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::GraphicalRendering")) (source inherited) (from (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::asInterconnectionDiagram"))))
      (effective-type (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::Rendering")) (source inherited) (from (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::renderings"))))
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
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::GraphicalRendering")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::Rendering")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::asInterconnectionDiagram")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::renderings")) (scopes any feature))
      (subtype (node (document "memory://snapshot/diagram_rendering_inherited.md") (path (named (kind package) (name "Renderings")) (named (kind view-def) (name "WiringView")) (anonymous (kind rendering) (ordinal 0)))) (scopes any feature))
    )
)
~~~
# NAVIGATION
~~~sexpr
(navigation
  (query (document "memory://snapshot/diagram_rendering_inherited.md") (range (start 1 19) (end 1 45)) (probe (position 1 19))
    (reference (id (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (path (named (kind package) (name "Renderings")) (anonymous (kind import) (ordinal 0))))) (kind namespaceImport) (ordinal 0) (authored-target "StandardViewDefinitions")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions")))))
    )
  )
  (query (document "memory://snapshot/diagram_rendering_inherited.md") (range (start 3 27) (end 3 46)) (probe (position 3 27))
    (reference (id (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::WiringView"))) (kind specialization) (ordinal 0) (authored-target "InterconnectionView")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::InterconnectionView")))))
    )
  )
  (query (document "memory://snapshot/diagram_rendering_inherited.md") (range (start 3 56) (end 3 62)) (probe (position 3 56))
    (reference (id (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (path (named (kind package) (name "Renderings")) (named (kind view-def) (name "WiringView")) (anonymous (kind rendering) (ordinal 0))))) (kind subsetting) (ordinal 0) (authored-target "wiring")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::wiring")))))
    )
  )
  (query (document "memory://snapshot/diagram_rendering_inherited.md") (range (start 5 20) (end 5 30)) (probe (position 5 20))
    (reference (id (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::selected"))) (kind featureTyping) (ordinal 0) (authored-target "WiringView")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::WiringView")))))
    )
  )
  (query (document "memory://snapshot/diagram_rendering_inherited.md") (range (start 5 40) (end 5 48)) (probe (position 5 40))
    (reference (id (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (path (named (kind package) (name "Renderings")) (named (kind view) (name "selected")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0) (authored-target "assembly")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::assembly")))))
    )
  )
  (query (document "memory://snapshot/diagram_rendering_inherited.md") (range (start 2 24) (end 2 55)) (probe (position 2 24))
    (reference (id (source (node (document "memory://snapshot/diagram_rendering_inherited.md") (qualified-name "Renderings::wiring"))) (kind subsetting) (ordinal 0) (authored-target "Views::asInterconnectionDiagram")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::asInterconnectionDiagram")))))
    )
  )
)
~~~
# GENERATED
## diagram.json
~~~json
{
  "schemaVersion": 15,
  "modelDigest": "blake3:71b28a372ddd237fd0adbad8d0540c0c518d2b4dff1cbe880b5cd5a41f70dbc6",
  "documents": [
    {
      "uri": "memory://snapshot/diagram_rendering_inherited.md",
      "sourceDomain": "workspace"
    }
  ],
  "sources": [
    {
      "document": 0,
      "range": [
        4,
        9,
        4,
        17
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
      "qualifiedName": "Renderings::assembly"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Renderings::selected"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Renderings::wiring"
    }
  ],
  "selectedView": {
    "reference": 1,
    "kind": "interconnection-view",
    "name": "selected",
    "source": 1
  },
  "rendering": {
    "kind": "interconnection-diagram",
    "status": "supported",
    "target": 2
  },
  "completeness": {
    "status": "complete",
    "reasons": []
  },
  "projection": {
    "edges": [],
    "exposedRoots": [
      0
    ],
    "kind": "interconnection-view",
    "metadata": {
      "connectors": [],
      "parts": [
        0
      ],
      "portFamilies": [],
      "ports": []
    },
    "nodes": [
      {
        "compartments": [],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "PartUsage",
        "multiplicity": null,
        "name": "assembly",
        "notationRole": "usage",
        "owner": null,
        "presentationKey": "p:7bcfdb3cfdf8473d76b6d7b2a66a97543031101fd17e8f9fe28ce61255421947",
        "reference": 0,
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
      "kind": "interconnection"
    }
  }
}

~~~
