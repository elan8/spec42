# META
~~~ini
description=General view draws exposed packages as folders containing their owned members, and nested packages closed with a members compartment
type=generate
libraries=standard
plugin=native:diagram
viewKind=general-view
viewDocument=diagram_general_packages.md
viewQualifiedName=PackageExample::overview
~~~
# SOURCE
~~~sysml
package PackageExample {
    private import StandardViewDefinitions::*;
    package Definitions {
        part def Vehicle;
        part def Engine;
        package Items {
            item def Fuel;
        }
    }
    library package Catalog {
        part def Wheel;
    }
    package Configurations {
        part vehicle : Definitions::Vehicle;
    }
    view overview : GeneralView {
        expose Definitions;
        expose Catalog;
        expose Configurations;
    }
}
~~~
# DIAGNOSTICS
~~~sexpr
(fixture-diagnostics
  (document "memory://snapshot/diagram_general_packages.md"
    (diagnostics
    )
  )
)
~~~
# SMG
~~~sexpr
(semantic-model
  (publication (phase resolved) (completeness complete) (has-evaluation true) (source-digest "blake3:18b22d5b132d1677cc71393b04cdda8a179ae73dfc8046d2202d83c32b70d22a") (admitted (standard-library 94)))
  (declarations
    (declaration (id (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample"))) (kind package) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_general_packages.md") (path (named (kind package) (name "PackageExample")) (anonymous (kind import) (ordinal 0))))) (kind import) (membership (kind import) (visibility private)) (authored (membership (kind import) (visibility private)) (relationships (namespaceImport (reference "StandardViewDefinitions") (import (shape namespace) (recursive false))))))
    (declaration (id (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Catalog"))) (kind library-package) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Catalog::Wheel"))) (kind part-def) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Configurations"))) (kind package) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Configurations::vehicle"))) (kind part) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "Definitions::Vehicle")))))
    (declaration (id (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Definitions"))) (kind package) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Definitions::Engine"))) (kind part-def) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Definitions::Items"))) (kind package) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Definitions::Items::Fuel"))) (kind item-def) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Definitions::Vehicle"))) (kind part-def) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::overview"))) (kind view) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "GeneralView")))))
    (declaration (id (node (document "memory://snapshot/diagram_general_packages.md") (path (named (kind package) (name "PackageExample")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 0))))) (kind expose) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (viewExpose (reference "Definitions")))))
    (declaration (id (node (document "memory://snapshot/diagram_general_packages.md") (path (named (kind package) (name "PackageExample")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 1))))) (kind expose) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (viewExpose (reference "Catalog")))))
    (declaration (id (node (document "memory://snapshot/diagram_general_packages.md") (path (named (kind package) (name "PackageExample")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 2))))) (kind expose) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (viewExpose (reference "Configurations")))))
  )
  (references
    (reference (id (source (node (document "memory://snapshot/diagram_general_packages.md") (path (named (kind package) (name "PackageExample")) (anonymous (kind import) (ordinal 0))))) (kind namespaceImport) (ordinal 0))
      (authored-target "StandardViewDefinitions")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Configurations::vehicle"))) (kind featureTyping) (ordinal 0))
      (authored-target "Definitions::Vehicle")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Definitions::Vehicle")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::overview"))) (kind featureTyping) (ordinal 0))
      (authored-target "GeneralView")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GeneralView")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_packages.md") (path (named (kind package) (name "PackageExample")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0))
      (authored-target "Definitions")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Definitions")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_packages.md") (path (named (kind package) (name "PackageExample")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 1))))) (kind viewExpose) (ordinal 0))
      (authored-target "Catalog")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Catalog")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_packages.md") (path (named (kind package) (name "PackageExample")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 2))))) (kind viewExpose) (ordinal 0))
      (authored-target "Configurations")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Configurations")))))
  )
  (relationships
    (relationship (kind typing) (source (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Configurations::vehicle"))) (target (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Definitions::Vehicle"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Configurations::vehicle"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind typing) (source (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::overview"))) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GeneralView"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::overview"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind viewExpose) (source (node (document "memory://snapshot/diagram_general_packages.md") (path (named (kind package) (name "PackageExample")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Definitions"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_packages.md") (path (named (kind package) (name "PackageExample")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0)))
    (relationship (kind viewExpose) (source (node (document "memory://snapshot/diagram_general_packages.md") (path (named (kind package) (name "PackageExample")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 1))))) (target (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Catalog"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_packages.md") (path (named (kind package) (name "PackageExample")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 1))))) (kind viewExpose) (ordinal 0)))
    (relationship (kind viewExpose) (source (node (document "memory://snapshot/diagram_general_packages.md") (path (named (kind package) (name "PackageExample")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 2))))) (target (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Configurations"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_packages.md") (path (named (kind package) (name "PackageExample")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 2))))) (kind viewExpose) (ordinal 0)))
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Catalog::Wheel"))) (target (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Configurations::vehicle"))) (target (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts"))) (provenance implied))
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Definitions::Engine"))) (target (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part"))) (provenance implied))
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Definitions::Items::Fuel"))) (target (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item"))) (provenance implied))
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Definitions::Vehicle"))) (target (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::overview"))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::views"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_general_packages.md") (path (named (kind package) (name "PackageExample")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::overview"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_general_packages.md") (path (named (kind package) (name "PackageExample")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 1))))) (target (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::overview"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_general_packages.md") (path (named (kind package) (name "PackageExample")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 2))))) (target (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::overview"))) (provenance implied))
  )
  (evaluation
  )
)
~~~
# TYPES
~~~sexpr
(types
    (declaration (id (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Catalog::Wheel")))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (scopes any subclassification))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Configurations::vehicle")))
      (type (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Definitions::Vehicle")) (provenance authored))
      (effective-type (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Definitions::Vehicle")) (source direct))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (source inherited) (from (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::items"))))
      (effective-type (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (source inherited) (from (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::objects"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (source inherited) (from (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts"))))
      (supertype (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Definitions::Vehicle")) (scopes any))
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
    (declaration (id (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Definitions::Engine")))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (scopes any subclassification))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Definitions::Items::Fuel")))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any subclassification))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Definitions::Vehicle")))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (scopes any subclassification))
      (subtype (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Configurations::vehicle")) (scopes any))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::overview")))
      (type (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GeneralView")) (provenance authored))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (source inherited) (from (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::items"))))
      (effective-type (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (source inherited) (from (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::objects"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (source inherited) (from (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts"))))
      (effective-type (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GeneralView")) (source direct))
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
      (supertype (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GeneralView")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::View")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::views")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_packages.md") (path (named (kind package) (name "PackageExample")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 0)))))
      (featured-by (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::overview")))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_packages.md") (path (named (kind package) (name "PackageExample")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 1)))))
      (featured-by (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::overview")))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_packages.md") (path (named (kind package) (name "PackageExample")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 2)))))
      (featured-by (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::overview")))
    )
)
~~~
# NAVIGATION
~~~sexpr
(navigation
  (query (document "memory://snapshot/diagram_general_packages.md") (range (start 1 19) (end 1 45)) (probe (position 1 19))
    (reference (id (source (node (document "memory://snapshot/diagram_general_packages.md") (path (named (kind package) (name "PackageExample")) (anonymous (kind import) (ordinal 0))))) (kind namespaceImport) (ordinal 0) (authored-target "StandardViewDefinitions")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_packages.md") (range (start 13 23) (end 13 43)) (probe (position 13 23))
    (reference (id (source (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Configurations::vehicle"))) (kind featureTyping) (ordinal 0) (authored-target "Definitions::Vehicle")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Definitions::Vehicle")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_packages.md") (range (start 15 20) (end 15 31)) (probe (position 15 20))
    (reference (id (source (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::overview"))) (kind featureTyping) (ordinal 0) (authored-target "GeneralView")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GeneralView")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_packages.md") (range (start 16 15) (end 16 26)) (probe (position 16 15))
    (reference (id (source (node (document "memory://snapshot/diagram_general_packages.md") (path (named (kind package) (name "PackageExample")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0) (authored-target "Definitions")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Definitions")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_packages.md") (range (start 17 15) (end 17 22)) (probe (position 17 15))
    (reference (id (source (node (document "memory://snapshot/diagram_general_packages.md") (path (named (kind package) (name "PackageExample")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 1))))) (kind viewExpose) (ordinal 0) (authored-target "Catalog")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Catalog")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_packages.md") (range (start 18 15) (end 18 29)) (probe (position 18 15))
    (reference (id (source (node (document "memory://snapshot/diagram_general_packages.md") (path (named (kind package) (name "PackageExample")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 2))))) (kind viewExpose) (ordinal 0) (authored-target "Configurations")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_packages.md") (qualified-name "PackageExample::Configurations")))))
    )
  )
)
~~~
# GENERATED
## diagram.json
~~~json
{
  "schemaVersion": 15,
  "modelDigest": "blake3:4c0330e1246ffd85924d7ac7787edaf7528dcadbff881b15db82e02b3f5ddf55",
  "documents": [
    {
      "uri": "memory://snapshot/diagram_general_packages.md",
      "sourceDomain": "workspace"
    }
  ],
  "sources": [
    {
      "document": 0,
      "range": [
        2,
        12,
        2,
        23
      ]
    },
    {
      "document": 0,
      "range": [
        3,
        17,
        3,
        24
      ]
    },
    {
      "document": 0,
      "range": [
        4,
        17,
        4,
        23
      ]
    },
    {
      "document": 0,
      "range": [
        5,
        16,
        5,
        21
      ]
    },
    {
      "document": 0,
      "range": [
        6,
        21,
        6,
        25
      ]
    },
    {
      "document": 0,
      "range": [
        9,
        20,
        9,
        27
      ]
    },
    {
      "document": 0,
      "range": [
        10,
        17,
        10,
        22
      ]
    },
    {
      "document": 0,
      "range": [
        12,
        12,
        12,
        26
      ]
    },
    {
      "document": 0,
      "range": [
        13,
        13,
        13,
        20
      ]
    },
    {
      "document": 0,
      "range": [
        13,
        23,
        13,
        43
      ]
    },
    {
      "document": 0,
      "range": [
        15,
        9,
        15,
        17
      ]
    }
  ],
  "references": [
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "PackageExample::Catalog"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "PackageExample::Catalog::Wheel"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "PackageExample::Configurations"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "PackageExample::Configurations::vehicle"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "PackageExample::Definitions"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "PackageExample::Definitions::Engine"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "PackageExample::Definitions::Items"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "PackageExample::Definitions::Items::Fuel"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "PackageExample::Definitions::Vehicle"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "PackageExample::overview"
    },
    {
      "kind": "relationship",
      "ordinal": 6,
      "relationshipKind": "containment",
      "source": 0
    },
    {
      "kind": "relationship",
      "ordinal": 4,
      "relationshipKind": "noncomposite-membership",
      "source": 2
    },
    {
      "kind": "relationship",
      "ordinal": 3,
      "relationshipKind": "typing",
      "source": 3
    },
    {
      "kind": "relationship",
      "ordinal": 5,
      "relationshipKind": "typing",
      "source": 3
    },
    {
      "kind": "relationship",
      "ordinal": 0,
      "relationshipKind": "containment",
      "source": 4
    },
    {
      "kind": "relationship",
      "ordinal": 2,
      "relationshipKind": "containment",
      "source": 4
    },
    {
      "kind": "relationship",
      "ordinal": 3,
      "relationshipKind": "containment",
      "source": 4
    },
    {
      "kind": "relationship",
      "ordinal": 1,
      "relationshipKind": "containment",
      "source": 6
    }
  ],
  "selectedView": {
    "reference": 9,
    "kind": "general-view",
    "name": "overview",
    "source": 10
  },
  "completeness": {
    "status": "complete",
    "reasons": []
  },
  "projection": {
    "edges": [
      {
        "kind": "containment",
        "navigation": 3,
        "origin": 3,
        "provenance": "authored",
        "reference": 14,
        "source": 2,
        "target": 3
      },
      {
        "kind": "containment",
        "navigation": 4,
        "origin": 4,
        "provenance": "authored",
        "reference": 17,
        "source": 3,
        "target": 4
      },
      {
        "kind": "containment",
        "navigation": 2,
        "origin": 5,
        "provenance": "authored",
        "reference": 15,
        "source": 2,
        "target": 5
      },
      {
        "kind": "containment",
        "navigation": 1,
        "origin": 6,
        "provenance": "authored",
        "reference": 16,
        "source": 2,
        "target": 6
      },
      {
        "kind": "noncomposite-membership",
        "navigation": 8,
        "origin": 8,
        "provenance": "authored",
        "reference": 11,
        "source": 7,
        "target": 8
      },
      {
        "kind": "typing",
        "navigation": 9,
        "origin": 8,
        "provenance": "authored",
        "reference": 13,
        "source": 8,
        "target": 6
      },
      {
        "kind": "containment",
        "navigation": 6,
        "origin": 1,
        "provenance": "authored",
        "reference": 10,
        "source": 0,
        "target": 1
      }
    ],
    "exposedRoots": [
      0,
      2,
      7
    ],
    "kind": "general-view",
    "metadata": {
      "roots": [
        0,
        2,
        7
      ]
    },
    "nodes": [
      {
        "compartments": [],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "LibraryPackage",
        "multiplicity": null,
        "name": "Catalog",
        "notationRole": "namespace",
        "owner": null,
        "presentationKey": "p:0781b74c36778fda97886d0244401b343506cee79dd4fd690cbeefa34d4588bb",
        "reference": 0,
        "source": 5,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "absent"
        }
      },
      {
        "compartments": [],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "PartDefinition",
        "multiplicity": null,
        "name": "Wheel",
        "notationRole": "definition",
        "owner": 0,
        "presentationKey": "p:d7724c77d6329a7e71975c4bdd2aac3a5b542f0eee80565f56601bab75972581",
        "reference": 1,
        "source": 6,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "absent"
        }
      },
      {
        "compartments": [],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "Package",
        "multiplicity": null,
        "name": "Definitions",
        "notationRole": "namespace",
        "owner": null,
        "presentationKey": "p:95208a5327257bd06d0def28a4079e25e393b302d761b3830e997534ac0b472b",
        "reference": 4,
        "source": 0,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "absent"
        }
      },
      {
        "compartments": [],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "Package",
        "multiplicity": null,
        "name": "Items",
        "notationRole": "namespace",
        "owner": 2,
        "presentationKey": "p:4d0ba882d926a28980ddb9226405029e03299564ff4868ebf737510c1c491992",
        "reference": 6,
        "source": 3,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "absent"
        }
      },
      {
        "compartments": [],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "ItemDefinition",
        "multiplicity": null,
        "name": "Fuel",
        "notationRole": "definition",
        "owner": 3,
        "presentationKey": "p:abea146146b34c5939994400bba3a013447ebaf52cec134e786cecb21cb633ae",
        "reference": 7,
        "source": 4,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "absent"
        }
      },
      {
        "compartments": [],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "PartDefinition",
        "multiplicity": null,
        "name": "Engine",
        "notationRole": "definition",
        "owner": 2,
        "presentationKey": "p:5b1c8ace7e24411e625c277411784331e3a453d77bba40ed1a42006e566ff32e",
        "reference": 5,
        "source": 2,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "absent"
        }
      },
      {
        "compartments": [],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "PartDefinition",
        "multiplicity": null,
        "name": "Vehicle",
        "notationRole": "definition",
        "owner": 2,
        "presentationKey": "p:e57e5ef17710f2cc2ec89402acfd7be38331aff6812921e63c2e7a83f09fb2c7",
        "reference": 8,
        "source": 1,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "absent"
        }
      },
      {
        "compartments": [
          {
            "kind": "parts",
            "members": [
              8
            ],
            "provenance": "direct"
          }
        ],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "Package",
        "multiplicity": null,
        "name": "Configurations",
        "notationRole": "namespace",
        "owner": null,
        "presentationKey": "p:f04897ac854daadee97979cecd3179f4e43907f4650b59a9a3a2ed7dcf48296e",
        "reference": 2,
        "source": 7,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "absent"
        }
      },
      {
        "compartments": [],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "PartUsage",
        "multiplicity": null,
        "name": "vehicle",
        "notationRole": "usage",
        "owner": 7,
        "presentationKey": "p:7b1cecbfa84352098bf2f1f7296c93a5f8a6a6fe257c70fd4d583a51f9ca3f8b",
        "reference": 3,
        "source": 8,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "resolved",
          "types": [
            {
              "label": "Vehicle",
              "reference": 8
            }
          ]
        }
      }
    ],
    "relationships": [
      {
        "kind": "typing",
        "navigation": 9,
        "provenance": "authored",
        "reference": 12,
        "source": 8,
        "target": {
          "node": 6,
          "status": "resolved"
        }
      }
    ],
    "scene": {
      "kind": "general"
    }
  }
}

~~~
