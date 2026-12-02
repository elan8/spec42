# META
~~~ini
description=A General View of a specialization tree lays out from the specific to the general, left to right
type=generate
libraries=standard
plugin=native:diagram
viewKind=general-view
viewDocument=diagram_general_specialization_tree.md
viewQualifiedName=Fleet::hierarchy
~~~
# SOURCE
~~~sysml
package Fleet {
    private import StandardViewDefinitions::*;
    part def Vehicle;
    part def RoadVehicle :> Vehicle;
    part def RailVehicle :> Vehicle;
    part def Car :> RoadVehicle;
    part def Truck :> RoadVehicle;
    part def Tram :> RailVehicle;
    part def ElectricCar :> Car;
    view hierarchy : GeneralView {
        expose Vehicle;
        expose RoadVehicle;
        expose RailVehicle;
        expose Car;
        expose Truck;
        expose Tram;
        expose ElectricCar;
    }
}
~~~
# DIAGNOSTICS
~~~sexpr
(fixture-diagnostics
  (document "memory://snapshot/diagram_general_specialization_tree.md"
    (diagnostics
    )
  )
)
~~~
# SMG
~~~sexpr
(semantic-model
  (publication (phase resolved) (completeness complete) (has-evaluation true) (source-digest "blake3:6ae9f28ac230ac59b7b4d3f8c525e1cc500e0023e210a9ef1f33818b80e38e2a") (admitted (standard-library 94)))
  (declarations
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet"))) (kind package) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (anonymous (kind import) (ordinal 0))))) (kind import) (membership (kind import) (visibility private)) (authored (membership (kind import) (visibility private)) (relationships (namespaceImport (reference "StandardViewDefinitions") (import (shape namespace) (recursive false))))))
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Car"))) (kind part-def) (membership (kind owning) (visibility default)) (authored (membership (kind owning) (visibility default)) (relationships (specialization (reference "RoadVehicle")))))
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::ElectricCar"))) (kind part-def) (membership (kind owning) (visibility default)) (authored (membership (kind owning) (visibility default)) (relationships (specialization (reference "Car")))))
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RailVehicle"))) (kind part-def) (membership (kind owning) (visibility default)) (authored (membership (kind owning) (visibility default)) (relationships (specialization (reference "Vehicle")))))
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RoadVehicle"))) (kind part-def) (membership (kind owning) (visibility default)) (authored (membership (kind owning) (visibility default)) (relationships (specialization (reference "Vehicle")))))
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Tram"))) (kind part-def) (membership (kind owning) (visibility default)) (authored (membership (kind owning) (visibility default)) (relationships (specialization (reference "RailVehicle")))))
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Truck"))) (kind part-def) (membership (kind owning) (visibility default)) (authored (membership (kind owning) (visibility default)) (relationships (specialization (reference "RoadVehicle")))))
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Vehicle"))) (kind part-def) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::hierarchy"))) (kind view) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "GeneralView")))))
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 0))))) (kind expose) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (viewExpose (reference "Vehicle")))))
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 1))))) (kind expose) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (viewExpose (reference "RoadVehicle")))))
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 2))))) (kind expose) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (viewExpose (reference "RailVehicle")))))
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 3))))) (kind expose) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (viewExpose (reference "Car")))))
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 4))))) (kind expose) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (viewExpose (reference "Truck")))))
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 5))))) (kind expose) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (viewExpose (reference "Tram")))))
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 6))))) (kind expose) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (viewExpose (reference "ElectricCar")))))
  )
  (references
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (anonymous (kind import) (ordinal 0))))) (kind namespaceImport) (ordinal 0))
      (authored-target "StandardViewDefinitions")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Car"))) (kind specialization) (ordinal 0))
      (authored-target "RoadVehicle")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RoadVehicle")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::ElectricCar"))) (kind specialization) (ordinal 0))
      (authored-target "Car")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Car")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RailVehicle"))) (kind specialization) (ordinal 0))
      (authored-target "Vehicle")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Vehicle")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RoadVehicle"))) (kind specialization) (ordinal 0))
      (authored-target "Vehicle")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Vehicle")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Tram"))) (kind specialization) (ordinal 0))
      (authored-target "RailVehicle")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RailVehicle")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Truck"))) (kind specialization) (ordinal 0))
      (authored-target "RoadVehicle")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RoadVehicle")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::hierarchy"))) (kind featureTyping) (ordinal 0))
      (authored-target "GeneralView")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GeneralView")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0))
      (authored-target "Vehicle")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Vehicle")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 1))))) (kind viewExpose) (ordinal 0))
      (authored-target "RoadVehicle")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RoadVehicle")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 2))))) (kind viewExpose) (ordinal 0))
      (authored-target "RailVehicle")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RailVehicle")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 3))))) (kind viewExpose) (ordinal 0))
      (authored-target "Car")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Car")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 4))))) (kind viewExpose) (ordinal 0))
      (authored-target "Truck")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Truck")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 5))))) (kind viewExpose) (ordinal 0))
      (authored-target "Tram")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Tram")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 6))))) (kind viewExpose) (ordinal 0))
      (authored-target "ElectricCar")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::ElectricCar")))))
  )
  (relationships
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Car"))) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RoadVehicle"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Car"))) (kind specialization) (ordinal 0)))
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::ElectricCar"))) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Car"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::ElectricCar"))) (kind specialization) (ordinal 0)))
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RailVehicle"))) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Vehicle"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RailVehicle"))) (kind specialization) (ordinal 0)))
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RoadVehicle"))) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Vehicle"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RoadVehicle"))) (kind specialization) (ordinal 0)))
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Tram"))) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RailVehicle"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Tram"))) (kind specialization) (ordinal 0)))
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Truck"))) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RoadVehicle"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Truck"))) (kind specialization) (ordinal 0)))
    (relationship (kind typing) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::hierarchy"))) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GeneralView"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::hierarchy"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind viewExpose) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Vehicle"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0)))
    (relationship (kind viewExpose) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 1))))) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RoadVehicle"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 1))))) (kind viewExpose) (ordinal 0)))
    (relationship (kind viewExpose) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 2))))) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RailVehicle"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 2))))) (kind viewExpose) (ordinal 0)))
    (relationship (kind viewExpose) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 3))))) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Car"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 3))))) (kind viewExpose) (ordinal 0)))
    (relationship (kind viewExpose) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 4))))) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Truck"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 4))))) (kind viewExpose) (ordinal 0)))
    (relationship (kind viewExpose) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 5))))) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Tram"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 5))))) (kind viewExpose) (ordinal 0)))
    (relationship (kind viewExpose) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 6))))) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::ElectricCar"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 6))))) (kind viewExpose) (ordinal 0)))
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Car"))) (target (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part"))) (provenance implied))
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::ElectricCar"))) (target (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part"))) (provenance implied))
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RailVehicle"))) (target (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part"))) (provenance implied))
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RoadVehicle"))) (target (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part"))) (provenance implied))
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Tram"))) (target (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part"))) (provenance implied))
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Truck"))) (target (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part"))) (provenance implied))
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Vehicle"))) (target (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::hierarchy"))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::views"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::hierarchy"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 1))))) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::hierarchy"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 2))))) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::hierarchy"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 3))))) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::hierarchy"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 4))))) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::hierarchy"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 5))))) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::hierarchy"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 6))))) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::hierarchy"))) (provenance implied))
  )
  (evaluation
  )
)
~~~
# TYPES
~~~sexpr
(types
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Car")))
      (supertype (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RoadVehicle")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Vehicle")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (scopes any subclassification))
      (subtype (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::ElectricCar")) (scopes any subclassification))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::ElectricCar")))
      (supertype (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Car")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RoadVehicle")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Vehicle")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (scopes any subclassification))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RailVehicle")))
      (supertype (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Vehicle")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (scopes any subclassification))
      (subtype (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Tram")) (scopes any subclassification))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RoadVehicle")))
      (supertype (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Vehicle")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (scopes any subclassification))
      (subtype (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Car")) (scopes any subclassification))
      (subtype (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Truck")) (scopes any subclassification))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Tram")))
      (supertype (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RailVehicle")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Vehicle")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (scopes any subclassification))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Truck")))
      (supertype (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RoadVehicle")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Vehicle")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (scopes any subclassification))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Vehicle")))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (scopes any subclassification))
      (subtype (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RailVehicle")) (scopes any subclassification))
      (subtype (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RoadVehicle")) (scopes any subclassification))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::hierarchy")))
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
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 0)))))
      (featured-by (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::hierarchy")))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 1)))))
      (featured-by (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::hierarchy")))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 2)))))
      (featured-by (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::hierarchy")))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 3)))))
      (featured-by (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::hierarchy")))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 4)))))
      (featured-by (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::hierarchy")))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 5)))))
      (featured-by (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::hierarchy")))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 6)))))
      (featured-by (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::hierarchy")))
    )
)
~~~
# NAVIGATION
~~~sexpr
(navigation
  (query (document "memory://snapshot/diagram_general_specialization_tree.md") (range (start 1 19) (end 1 45)) (probe (position 1 19))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (anonymous (kind import) (ordinal 0))))) (kind namespaceImport) (ordinal 0) (authored-target "StandardViewDefinitions")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_specialization_tree.md") (range (start 5 20) (end 5 31)) (probe (position 5 20))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Car"))) (kind specialization) (ordinal 0) (authored-target "RoadVehicle")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RoadVehicle")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_specialization_tree.md") (range (start 8 28) (end 8 31)) (probe (position 8 28))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::ElectricCar"))) (kind specialization) (ordinal 0) (authored-target "Car")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Car")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_specialization_tree.md") (range (start 4 28) (end 4 35)) (probe (position 4 28))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RailVehicle"))) (kind specialization) (ordinal 0) (authored-target "Vehicle")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Vehicle")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_specialization_tree.md") (range (start 3 28) (end 3 35)) (probe (position 3 28))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RoadVehicle"))) (kind specialization) (ordinal 0) (authored-target "Vehicle")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Vehicle")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_specialization_tree.md") (range (start 7 21) (end 7 32)) (probe (position 7 21))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Tram"))) (kind specialization) (ordinal 0) (authored-target "RailVehicle")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RailVehicle")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_specialization_tree.md") (range (start 6 22) (end 6 33)) (probe (position 6 22))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Truck"))) (kind specialization) (ordinal 0) (authored-target "RoadVehicle")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RoadVehicle")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_specialization_tree.md") (range (start 9 21) (end 9 32)) (probe (position 9 21))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::hierarchy"))) (kind featureTyping) (ordinal 0) (authored-target "GeneralView")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GeneralView")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_specialization_tree.md") (range (start 10 15) (end 10 22)) (probe (position 10 15))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0) (authored-target "Vehicle")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Vehicle")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_specialization_tree.md") (range (start 11 15) (end 11 26)) (probe (position 11 15))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 1))))) (kind viewExpose) (ordinal 0) (authored-target "RoadVehicle")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RoadVehicle")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_specialization_tree.md") (range (start 12 15) (end 12 26)) (probe (position 12 15))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 2))))) (kind viewExpose) (ordinal 0) (authored-target "RailVehicle")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::RailVehicle")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_specialization_tree.md") (range (start 13 15) (end 13 18)) (probe (position 13 15))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 3))))) (kind viewExpose) (ordinal 0) (authored-target "Car")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Car")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_specialization_tree.md") (range (start 14 15) (end 14 20)) (probe (position 14 15))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 4))))) (kind viewExpose) (ordinal 0) (authored-target "Truck")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Truck")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_specialization_tree.md") (range (start 15 15) (end 15 19)) (probe (position 15 15))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 5))))) (kind viewExpose) (ordinal 0) (authored-target "Tram")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::Tram")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_specialization_tree.md") (range (start 16 15) (end 16 26)) (probe (position 16 15))
    (reference (id (source (node (document "memory://snapshot/diagram_general_specialization_tree.md") (path (named (kind package) (name "Fleet")) (named (kind view) (name "hierarchy")) (anonymous (kind expose) (ordinal 6))))) (kind viewExpose) (ordinal 0) (authored-target "ElectricCar")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_specialization_tree.md") (qualified-name "Fleet::ElectricCar")))))
    )
  )
)
~~~
# GENERATED
## diagram.json
~~~json
{
  "schemaVersion": 15,
  "modelDigest": "blake3:7fcb2fc2a5a10fc25f2eb43721c33d117909b65ff94c61de96f02a80dd73be7d",
  "documents": [
    {
      "uri": "memory://snapshot/diagram_general_specialization_tree.md",
      "sourceDomain": "workspace"
    }
  ],
  "sources": [
    {
      "document": 0,
      "range": [
        2,
        13,
        2,
        20
      ]
    },
    {
      "document": 0,
      "range": [
        3,
        13,
        3,
        24
      ]
    },
    {
      "document": 0,
      "range": [
        3,
        28,
        3,
        35
      ]
    },
    {
      "document": 0,
      "range": [
        4,
        13,
        4,
        24
      ]
    },
    {
      "document": 0,
      "range": [
        4,
        28,
        4,
        35
      ]
    },
    {
      "document": 0,
      "range": [
        5,
        13,
        5,
        16
      ]
    },
    {
      "document": 0,
      "range": [
        5,
        20,
        5,
        31
      ]
    },
    {
      "document": 0,
      "range": [
        6,
        13,
        6,
        18
      ]
    },
    {
      "document": 0,
      "range": [
        6,
        22,
        6,
        33
      ]
    },
    {
      "document": 0,
      "range": [
        7,
        13,
        7,
        17
      ]
    },
    {
      "document": 0,
      "range": [
        7,
        21,
        7,
        32
      ]
    },
    {
      "document": 0,
      "range": [
        8,
        13,
        8,
        24
      ]
    },
    {
      "document": 0,
      "range": [
        8,
        28,
        8,
        31
      ]
    },
    {
      "document": 0,
      "range": [
        9,
        9,
        9,
        18
      ]
    }
  ],
  "references": [
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Fleet::Car"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Fleet::ElectricCar"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Fleet::RailVehicle"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Fleet::RoadVehicle"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Fleet::Tram"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Fleet::Truck"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Fleet::Vehicle"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Fleet::hierarchy"
    },
    {
      "kind": "relationship",
      "ordinal": 0,
      "relationshipKind": "specializes",
      "source": 0
    },
    {
      "kind": "relationship",
      "ordinal": 3,
      "relationshipKind": "specializes",
      "source": 1
    },
    {
      "kind": "relationship",
      "ordinal": 7,
      "relationshipKind": "specializes",
      "source": 1
    },
    {
      "kind": "relationship",
      "ordinal": 4,
      "relationshipKind": "specializes",
      "source": 2
    },
    {
      "kind": "relationship",
      "ordinal": 9,
      "relationshipKind": "specializes",
      "source": 2
    },
    {
      "kind": "relationship",
      "ordinal": 5,
      "relationshipKind": "specializes",
      "source": 3
    },
    {
      "kind": "relationship",
      "ordinal": 11,
      "relationshipKind": "specializes",
      "source": 3
    },
    {
      "kind": "relationship",
      "ordinal": 1,
      "relationshipKind": "specializes",
      "source": 4
    },
    {
      "kind": "relationship",
      "ordinal": 2,
      "relationshipKind": "specializes",
      "source": 4
    },
    {
      "kind": "relationship",
      "ordinal": 2,
      "relationshipKind": "specializes",
      "source": 5
    },
    {
      "kind": "relationship",
      "ordinal": 4,
      "relationshipKind": "specializes",
      "source": 5
    }
  ],
  "selectedView": {
    "reference": 7,
    "kind": "general-view",
    "name": "hierarchy",
    "source": 13
  },
  "completeness": {
    "status": "complete",
    "reasons": []
  },
  "projection": {
    "edges": [
      {
        "kind": "specializes",
        "navigation": 6,
        "origin": 3,
        "provenance": "authored",
        "reference": 8,
        "source": 3,
        "target": 2
      },
      {
        "kind": "specializes",
        "navigation": 10,
        "origin": 4,
        "provenance": "authored",
        "reference": 15,
        "source": 4,
        "target": 1
      },
      {
        "kind": "specializes",
        "navigation": 8,
        "origin": 5,
        "provenance": "authored",
        "reference": 17,
        "source": 5,
        "target": 2
      },
      {
        "kind": "specializes",
        "navigation": 12,
        "origin": 0,
        "provenance": "authored",
        "reference": 9,
        "source": 0,
        "target": 3
      },
      {
        "kind": "specializes",
        "navigation": 4,
        "origin": 1,
        "provenance": "authored",
        "reference": 11,
        "source": 1,
        "target": 6
      },
      {
        "kind": "specializes",
        "navigation": 2,
        "origin": 2,
        "provenance": "authored",
        "reference": 13,
        "source": 2,
        "target": 6
      }
    ],
    "exposedRoots": [
      0,
      1,
      2,
      3,
      4,
      5,
      6
    ],
    "kind": "general-view",
    "metadata": {
      "roots": [
        0,
        1,
        2,
        3,
        4,
        5,
        6
      ]
    },
    "nodes": [
      {
        "compartments": [],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "PartDefinition",
        "multiplicity": null,
        "name": "ElectricCar",
        "notationRole": "definition",
        "owner": null,
        "presentationKey": "p:0c2e22f9f123693515c8bc9ece500095a4e83d253056e02d04d36aa2779625b3",
        "reference": 1,
        "source": 11,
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
        "name": "RailVehicle",
        "notationRole": "definition",
        "owner": null,
        "presentationKey": "p:74394da973fdf123f922fe6e591711a3f0ae959234b531260dbe83d83b0edea5",
        "reference": 2,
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
        "metaclass": "PartDefinition",
        "multiplicity": null,
        "name": "RoadVehicle",
        "notationRole": "definition",
        "owner": null,
        "presentationKey": "p:8e32de388b6d4ed2968180e6bea51388aef674c4679e9990126b6dab16d75e82",
        "reference": 3,
        "source": 1,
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
        "name": "Car",
        "notationRole": "definition",
        "owner": null,
        "presentationKey": "p:ee128eeec32bbea468bda802931a68244c12bd493b2b416817ee2d5c47165045",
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
        "name": "Tram",
        "notationRole": "definition",
        "owner": null,
        "presentationKey": "p:50ded8993524b11905c2b50620deef06d4ee7c33325c528f45e377138111c949",
        "reference": 4,
        "source": 9,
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
        "name": "Truck",
        "notationRole": "definition",
        "owner": null,
        "presentationKey": "p:f2dde49f51fbb1255d5a4e7c7f187902aee4d1d942e0e1dc3b8f0357d8c79c22",
        "reference": 5,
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
        "metaclass": "PartDefinition",
        "multiplicity": null,
        "name": "Vehicle",
        "notationRole": "definition",
        "owner": null,
        "presentationKey": "p:0a4b98da44a50268bce29be423774a8069880e98684dd6968034aacea49178af",
        "reference": 6,
        "source": 0,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "absent"
        }
      }
    ],
    "relationships": [
      {
        "kind": "specializes",
        "navigation": 6,
        "provenance": "authored",
        "reference": 8,
        "source": 3,
        "target": {
          "node": 2,
          "status": "resolved"
        }
      },
      {
        "kind": "specializes",
        "navigation": 10,
        "provenance": "authored",
        "reference": 16,
        "source": 4,
        "target": {
          "node": 1,
          "status": "resolved"
        }
      },
      {
        "kind": "specializes",
        "navigation": 8,
        "provenance": "authored",
        "reference": 18,
        "source": 5,
        "target": {
          "node": 2,
          "status": "resolved"
        }
      },
      {
        "kind": "specializes",
        "navigation": 12,
        "provenance": "authored",
        "reference": 10,
        "source": 0,
        "target": {
          "node": 3,
          "status": "resolved"
        }
      },
      {
        "kind": "specializes",
        "navigation": 4,
        "provenance": "authored",
        "reference": 12,
        "source": 1,
        "target": {
          "node": 6,
          "status": "resolved"
        }
      },
      {
        "kind": "specializes",
        "navigation": 2,
        "provenance": "authored",
        "reference": 14,
        "source": 2,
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
