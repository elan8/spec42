# META
~~~ini
description=An element table uses requirement short names, documentation and ordered column views
type=generate
libraries=standard
plugin=native:diagram
viewKind=general-view
viewDocument=diagram_element_table_general.md
viewQualifiedName=RequirementsTable::selected
~~~
# SOURCE
~~~sysml
package RequirementsTable {
    private import StandardViewDefinitions::*;
    rendering requirementTable :> Views::asElementTable {
        view parameters :> columnView {
            filter @SysML::AttributeUsage;
        }
        view structure :> columnView {
            filter @SysML::PartUsage;
        }
    }
    requirement def <'REQ-01'> Temperature {
        doc /* The controller shall measure temperature. */
        attribute ceiling;
    }
    part unrelated;
    view selected : GeneralView {
        expose RequirementsTable::*;
        filter @SysML::RequirementDefinition;
        render requirementTable;
    }
}
~~~
# DIAGNOSTICS
~~~sexpr
(fixture-diagnostics
  (document "memory://snapshot/diagram_element_table_general.md"
    (diagnostics
    )
  )
)
~~~
# SMG
~~~sexpr
(semantic-model
  (publication (phase resolved) (completeness complete) (has-evaluation true) (source-digest "blake3:ee104c92bea0dcdd501f1d37ef8c88951dcc4b7d7dadbb7c609063b5578236b7") (admitted (standard-library 94)))
  (declarations
    (declaration (id (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable"))) (kind package) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_element_table_general.md") (path (named (kind package) (name "RequirementsTable")) (anonymous (kind import) (ordinal 0))))) (kind import) (membership (kind import) (visibility private)) (authored (membership (kind import) (visibility private)) (relationships (namespaceImport (reference "StandardViewDefinitions") (import (shape namespace) (recursive false))))))
    (declaration (id (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::Temperature"))) (kind requirement-def) (membership (kind owning) (visibility default)) (facts (short-name "REQ-01")))
    (declaration (id (node (document "memory://snapshot/diagram_element_table_general.md") (path (named (kind package) (name "RequirementsTable")) (named (kind requirement-def) (name "Temperature")) (anonymous (kind documentation) (ordinal 0))))) (kind documentation) (membership (kind owning) (visibility default)) (documentation (doc (text "The controller shall measure temperature. "))))
    (declaration (id (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::Temperature::ceiling"))) (kind attribute) (membership (kind feature) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable"))) (kind rendering) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (subsetting (reference "Views::asElementTable")))))
    (declaration (id (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::parameters"))) (kind view) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (subsetting (reference "columnView")) (filterMetadataTest (reference "SysML::AttributeUsage")))))
    (declaration (id (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::structure"))) (kind view) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (subsetting (reference "columnView")) (filterMetadataTest (reference "SysML::PartUsage")))))
    (declaration (id (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::selected"))) (kind view) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "GeneralView")) (filterMetadataTest (reference "SysML::RequirementDefinition")))))
    (declaration (id (node (document "memory://snapshot/diagram_element_table_general.md") (path (named (kind package) (name "RequirementsTable")) (named (kind view) (name "selected")) (anonymous (kind expose) (ordinal 0))))) (kind expose) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (viewExpose (reference "RequirementsTable")))))
    (declaration (id (node (document "memory://snapshot/diagram_element_table_general.md") (path (named (kind package) (name "RequirementsTable")) (named (kind view) (name "selected")) (anonymous (kind rendering) (ordinal 0))))) (kind rendering) (membership (kind feature) (visibility default) (role view-rendering)) (authored (membership (kind feature) (visibility default) (role view-rendering)) (relationships (subsetting (reference "requirementTable")))))
    (declaration (id (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::unrelated"))) (kind part) (membership (kind feature) (visibility default)))
  )
  (references
    (reference (id (source (node (document "memory://snapshot/diagram_element_table_general.md") (path (named (kind package) (name "RequirementsTable")) (anonymous (kind import) (ordinal 0))))) (kind namespaceImport) (ordinal 0))
      (authored-target "StandardViewDefinitions")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions")))))
    (reference (id (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable"))) (kind subsetting) (ordinal 0))
      (authored-target "Views::asElementTable")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::asElementTable")))))
    (reference (id (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::parameters"))) (kind subsetting) (ordinal 0))
      (authored-target "columnView")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::asElementTable::columnView")))))
    (reference (id (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::parameters"))) (kind filterMetadataTest) (ordinal 0))
      (authored-target "SysML::AttributeUsage")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/sys_ml.md") (qualified-name "SysML::Systems::AttributeUsage")))))
    (reference (id (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::structure"))) (kind subsetting) (ordinal 0))
      (authored-target "columnView")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::asElementTable::columnView")))))
    (reference (id (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::structure"))) (kind filterMetadataTest) (ordinal 0))
      (authored-target "SysML::PartUsage")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/sys_ml.md") (qualified-name "SysML::Systems::PartUsage")))))
    (reference (id (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::selected"))) (kind featureTyping) (ordinal 0))
      (authored-target "GeneralView")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GeneralView")))))
    (reference (id (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::selected"))) (kind filterMetadataTest) (ordinal 0))
      (authored-target "SysML::RequirementDefinition")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/sys_ml.md") (qualified-name "SysML::Systems::RequirementDefinition")))))
    (reference (id (source (node (document "memory://snapshot/diagram_element_table_general.md") (path (named (kind package) (name "RequirementsTable")) (named (kind view) (name "selected")) (anonymous (kind rendering) (ordinal 0))))) (kind subsetting) (ordinal 0))
      (authored-target "requirementTable")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable")))))
    (reference (id (source (node (document "memory://snapshot/diagram_element_table_general.md") (path (named (kind package) (name "RequirementsTable")) (named (kind view) (name "selected")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0))
      (authored-target "RequirementsTable")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable")))))
  )
  (relationships
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable"))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::asElementTable"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable"))) (kind subsetting) (ordinal 0)))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::parameters"))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::asElementTable::columnView"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::parameters"))) (kind subsetting) (ordinal 0)))
    (relationship (kind filterMetadataTest) (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::parameters"))) (target (node (document "memory://snapshot/sysml.library/sys_ml.md") (qualified-name "SysML::Systems::AttributeUsage"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::parameters"))) (kind filterMetadataTest) (ordinal 0)))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::structure"))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::asElementTable::columnView"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::structure"))) (kind subsetting) (ordinal 0)))
    (relationship (kind filterMetadataTest) (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::structure"))) (target (node (document "memory://snapshot/sysml.library/sys_ml.md") (qualified-name "SysML::Systems::PartUsage"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::structure"))) (kind filterMetadataTest) (ordinal 0)))
    (relationship (kind typing) (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::selected"))) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GeneralView"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::selected"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind filterMetadataTest) (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::selected"))) (target (node (document "memory://snapshot/sysml.library/sys_ml.md") (qualified-name "SysML::Systems::RequirementDefinition"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::selected"))) (kind filterMetadataTest) (ordinal 0)))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_element_table_general.md") (path (named (kind package) (name "RequirementsTable")) (named (kind view) (name "selected")) (anonymous (kind rendering) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_element_table_general.md") (path (named (kind package) (name "RequirementsTable")) (named (kind view) (name "selected")) (anonymous (kind rendering) (ordinal 0))))) (kind subsetting) (ordinal 0)))
    (relationship (kind viewExpose) (source (node (document "memory://snapshot/diagram_element_table_general.md") (path (named (kind package) (name "RequirementsTable")) (named (kind view) (name "selected")) (anonymous (kind expose) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_element_table_general.md") (path (named (kind package) (name "RequirementsTable")) (named (kind view) (name "selected")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0)))
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::Temperature"))) (target (node (document "memory://snapshot/sysml.library/requirements.md") (qualified-name "Requirements::RequirementCheck"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::Temperature::ceiling"))) (target (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::dataValues"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::Temperature::ceiling"))) (target (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::Temperature"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable"))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::renderings"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::parameters"))) (target (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::parameters"))) (target (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::parameters"))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::views"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::structure"))) (target (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::structure"))) (target (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::structure"))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::views"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::selected"))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::views"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_element_table_general.md") (path (named (kind package) (name "RequirementsTable")) (named (kind view) (name "selected")) (anonymous (kind rendering) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_element_table_general.md") (path (named (kind package) (name "RequirementsTable")) (named (kind view) (name "selected")) (anonymous (kind expose) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::selected"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_element_table_general.md") (path (named (kind package) (name "RequirementsTable")) (named (kind view) (name "selected")) (anonymous (kind rendering) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::selected"))) (provenance implied))
    (relationship (kind redefinition) (source (node (document "memory://snapshot/diagram_element_table_general.md") (path (named (kind package) (name "RequirementsTable")) (named (kind view) (name "selected")) (anonymous (kind rendering) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::View::viewRendering"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_element_table_general.md") (path (named (kind package) (name "RequirementsTable")) (named (kind view) (name "selected")) (anonymous (kind rendering) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::renderings"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::unrelated"))) (target (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts"))) (provenance implied))
  )
  (evaluation
    (filter (owner (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::parameters"))) (form view) (state unsupported) (start 4 19) (end 4 41))
    (filter (owner (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::structure"))) (form view) (state unsupported) (start 7 19) (end 7 36))
    (filter (owner (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::selected"))) (form view) (state unsupported) (start 17 15) (end 17 44))
  )
)
~~~
# TYPES
~~~sexpr
(types
    (declaration (id (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::Temperature")))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/constraints.md") (qualified-name "Constraints::ConstraintCheck")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::BooleanEvaluation")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Evaluation")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/requirements.md") (qualified-name "Requirements::RequirementCheck")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/requirements.md") (qualified-name "Requirements::RequirementConstraintCheck")) (scopes any subclassification))
    )
    (declaration (id (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::Temperature::ceiling")))
      (featured-by (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::Temperature")))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::DataValue")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::dataValues"))))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::DataValue")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::dataValues")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable")))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (source inherited) (from (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::items"))))
      (effective-type (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (source inherited) (from (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::objects"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (source inherited) (from (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts"))))
      (effective-type (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::Rendering")) (source inherited) (from (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::renderings"))))
      (effective-type (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::TabularRendering")) (source inherited) (from (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::asElementTable"))))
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
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::TabularRendering")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::asElementTable")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::renderings")) (scopes any feature))
      (subtype (node (document "memory://snapshot/diagram_element_table_general.md") (path (named (kind package) (name "RequirementsTable")) (named (kind view) (name "selected")) (anonymous (kind rendering) (ordinal 0)))) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::parameters")))
      (featured-by (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable")))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (source inherited) (from (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::items"))))
      (effective-type (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (source inherited) (from (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::objects"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (source inherited) (from (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts"))))
      (effective-type (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::View")) (source inherited) (from (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::views"))))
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
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::View")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::asElementTable::columnView")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::views")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::structure")))
      (featured-by (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable")))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (source inherited) (from (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::items"))))
      (effective-type (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (source inherited) (from (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::objects"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (source inherited) (from (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts"))))
      (effective-type (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::View")) (source inherited) (from (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::views"))))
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
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::View")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::asElementTable::columnView")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::views")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::selected")))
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
    (declaration (id (node (document "memory://snapshot/diagram_element_table_general.md") (path (named (kind package) (name "RequirementsTable")) (named (kind view) (name "selected")) (anonymous (kind expose) (ordinal 0)))))
      (featured-by (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::selected")))
    )
    (declaration (id (node (document "memory://snapshot/diagram_element_table_general.md") (path (named (kind package) (name "RequirementsTable")) (named (kind view) (name "selected")) (anonymous (kind rendering) (ordinal 0)))))
      (featured-by (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::selected")))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (source inherited) (from (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::items"))))
      (effective-type (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (source inherited) (from (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::objects"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (source inherited) (from (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts"))))
      (effective-type (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::Rendering")) (source inherited) (from (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::View::viewRendering"))))
      (effective-type (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::Rendering")) (source inherited) (from (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::renderings"))))
      (effective-type (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::TabularRendering")) (source inherited) (from (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::asElementTable"))))
      (supertype (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable")) (scopes any feature))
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
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::TabularRendering")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::View::viewRendering")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::asElementTable")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::renderings")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::unrelated")))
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
)
~~~
# NAVIGATION
~~~sexpr
(navigation
  (query (document "memory://snapshot/diagram_element_table_general.md") (range (start 1 19) (end 1 45)) (probe (position 1 19))
    (reference (id (source (node (document "memory://snapshot/diagram_element_table_general.md") (path (named (kind package) (name "RequirementsTable")) (anonymous (kind import) (ordinal 0))))) (kind namespaceImport) (ordinal 0) (authored-target "StandardViewDefinitions")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions")))))
    )
  )
  (query (document "memory://snapshot/diagram_element_table_general.md") (range (start 2 34) (end 2 55)) (probe (position 2 34))
    (reference (id (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable"))) (kind subsetting) (ordinal 0) (authored-target "Views::asElementTable")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::asElementTable")))))
    )
  )
  (query (document "memory://snapshot/diagram_element_table_general.md") (range (start 3 27) (end 3 37)) (probe (position 3 27))
    (reference (id (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::parameters"))) (kind subsetting) (ordinal 0) (authored-target "columnView")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::asElementTable::columnView")))))
    )
  )
  (query (document "memory://snapshot/diagram_element_table_general.md") (range (start 4 20) (end 4 41)) (probe (position 4 20))
    (reference (id (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::parameters"))) (kind filterMetadataTest) (ordinal 0) (authored-target "SysML::AttributeUsage")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/sys_ml.md") (qualified-name "SysML::Systems::AttributeUsage")))))
    )
  )
  (query (document "memory://snapshot/diagram_element_table_general.md") (range (start 6 26) (end 6 36)) (probe (position 6 26))
    (reference (id (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::structure"))) (kind subsetting) (ordinal 0) (authored-target "columnView")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::asElementTable::columnView")))))
    )
  )
  (query (document "memory://snapshot/diagram_element_table_general.md") (range (start 7 20) (end 7 36)) (probe (position 7 20))
    (reference (id (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable::structure"))) (kind filterMetadataTest) (ordinal 0) (authored-target "SysML::PartUsage")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/sys_ml.md") (qualified-name "SysML::Systems::PartUsage")))))
    )
  )
  (query (document "memory://snapshot/diagram_element_table_general.md") (range (start 15 20) (end 15 31)) (probe (position 15 20))
    (reference (id (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::selected"))) (kind featureTyping) (ordinal 0) (authored-target "GeneralView")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GeneralView")))))
    )
  )
  (query (document "memory://snapshot/diagram_element_table_general.md") (range (start 17 16) (end 17 44)) (probe (position 17 16))
    (reference (id (source (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::selected"))) (kind filterMetadataTest) (ordinal 0) (authored-target "SysML::RequirementDefinition")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/sys_ml.md") (qualified-name "SysML::Systems::RequirementDefinition")))))
    )
  )
  (query (document "memory://snapshot/diagram_element_table_general.md") (range (start 18 15) (end 18 31)) (probe (position 18 15))
    (reference (id (source (node (document "memory://snapshot/diagram_element_table_general.md") (path (named (kind package) (name "RequirementsTable")) (named (kind view) (name "selected")) (anonymous (kind rendering) (ordinal 0))))) (kind subsetting) (ordinal 0) (authored-target "requirementTable")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable::requirementTable")))))
    )
  )
  (query (document "memory://snapshot/diagram_element_table_general.md") (range (start 16 15) (end 16 35)) (probe (position 16 15))
    (reference (id (source (node (document "memory://snapshot/diagram_element_table_general.md") (path (named (kind package) (name "RequirementsTable")) (named (kind view) (name "selected")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0) (authored-target "RequirementsTable")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_element_table_general.md") (qualified-name "RequirementsTable")))))
    )
  )
)
~~~
# GENERATED
## diagram.json
~~~json
{
  "schemaVersion": 15,
  "modelDigest": "blake3:385aa35cd72beea8a4312863961361e7c7609a94966cd7a2ff0f0f220ca59f29",
  "documents": [
    {
      "uri": "memory://snapshot/diagram_element_table_general.md",
      "sourceDomain": "workspace"
    }
  ],
  "sources": [
    {
      "document": 0,
      "range": [
        10,
        31,
        10,
        42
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
      "qualifiedName": "RequirementsTable::Temperature"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "RequirementsTable::requirementTable"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "RequirementsTable::requirementTable::parameters"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "RequirementsTable::requirementTable::structure"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "RequirementsTable::selected"
    }
  ],
  "selectedView": {
    "reference": 4,
    "kind": "general-view",
    "name": "selected",
    "source": 1
  },
  "rendering": {
    "kind": "element-table",
    "status": "supported",
    "target": 1
  },
  "elementTable": {
    "columns": [
      {
        "kind": "identifier"
      },
      {
        "kind": "name"
      },
      {
        "kind": "documentation"
      },
      {
        "kind": "view",
        "reference": 2,
        "name": "parameters"
      },
      {
        "kind": "view",
        "reference": 3,
        "name": "structure"
      }
    ],
    "rows": [
      {
        "reference": 0,
        "source": 0,
        "cells": [
          "REQ-01",
          "Temperature",
          "The controller shall measure temperature.",
          "ceiling",
          "stakeholders, actors"
        ]
      }
    ]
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
    "kind": "general-view",
    "metadata": {
      "roots": [
        0
      ]
    },
    "nodes": [
      {
        "compartments": [],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "RequirementDefinition",
        "multiplicity": null,
        "name": "Temperature",
        "notationRole": "definition",
        "owner": null,
        "presentationKey": "p:913a7c3a7ac2c95e0bc12eb7705d04e40b0c649b64b564f2c4bc224dc3346a83",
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
      "kind": "general"
    }
  }
}

~~~
