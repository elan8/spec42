# META
~~~ini
description=General view orders the steps of a use case by its successions and carries their documentation
type=generate
libraries=standard
plugin=native:diagram
viewKind=general-view
viewDocument=diagram_general_use_case_steps.md
viewQualifiedName=Braking::overview
~~~
# SOURCE
~~~sysml
package Braking {
    private import StandardViewDefinitions::*;
    part def Driver;
    part def Car;
    use case def Brake {
        subject car : Car;
        actor driver : Driver;
        objective { doc /* Following traffic sees the stop lamps in time, whatever the weather, the time of day and the distance to the car in front. */ }
        first start;
        then action pressPedal { doc /* The driver presses the pedal. */ }
        then action lightLamps { doc /* The car lights the stop lamps. */ }
        then done;
    }
    view overview : GeneralView { expose Brake; }
}
~~~
# DIAGNOSTICS
~~~sexpr
(fixture-diagnostics
  (document "memory://snapshot/diagram_general_use_case_steps.md"
    (diagnostics
    )
  )
)
~~~
# SMG
~~~sexpr
(semantic-model
  (publication (phase resolved) (completeness complete) (has-evaluation true) (source-digest "blake3:9c2e599e887c4176e492fcbc42f333285ef12878cbb75ae9e231c5b9326f5a0a") (admitted (standard-library 94)))
  (declarations
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking"))) (kind package) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (anonymous (kind import) (ordinal 0))))) (kind import) (membership (kind import) (visibility private)) (authored (membership (kind import) (visibility private)) (relationships (namespaceImport (reference "StandardViewDefinitions") (import (shape namespace) (recursive false))))))
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake"))) (kind use-case-def) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind use-case-def) (name "Brake")) (anonymous (kind succession) (ordinal 0))))) (kind succession) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (succession (reference "start")))))
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind use-case-def) (name "Brake")) (anonymous (kind then-continuation) (ordinal 0))))) (kind then-continuation) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (thenTarget (reference "done")))))
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::car"))) (kind subject) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "Car")))))
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::driver"))) (kind case-actor) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "Driver")))))
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::lightLamps"))) (kind action) (membership (kind feature) (visibility default)) (facts (modifiers composite)))
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind use-case-def) (name "Brake")) (named (kind action) (name "lightLamps")) (anonymous (kind documentation) (ordinal 0))))) (kind documentation) (membership (kind owning) (visibility default)) (documentation (doc (text "The car lights the stop lamps. "))))
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::objective"))) (kind objective-requirement) (membership (kind feature) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind use-case-def) (name "Brake")) (named (kind objective-requirement) (name "objective")) (anonymous (kind documentation) (ordinal 0))))) (kind documentation) (membership (kind owning) (visibility default)) (documentation (doc (text "Following traffic sees the stop lamps in time, whatever the weather, the time of day and the distance to the car in front. "))))
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::pressPedal"))) (kind action) (membership (kind feature) (visibility default)) (facts (modifiers composite)))
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind use-case-def) (name "Brake")) (named (kind action) (name "pressPedal")) (anonymous (kind documentation) (ordinal 0))))) (kind documentation) (membership (kind owning) (visibility default)) (documentation (doc (text "The driver presses the pedal. "))))
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Car"))) (kind part-def) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Driver"))) (kind part-def) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::overview"))) (kind view) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "GeneralView")))))
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 0))))) (kind expose) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (viewExpose (reference "Brake")))))
  )
  (references
    (reference (id (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (anonymous (kind import) (ordinal 0))))) (kind namespaceImport) (ordinal 0))
      (authored-target "StandardViewDefinitions")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind use-case-def) (name "Brake")) (anonymous (kind succession) (ordinal 0))))) (kind succession) (ordinal 0))
      (authored-target "start")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase::start")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind use-case-def) (name "Brake")) (anonymous (kind then-continuation) (ordinal 0))))) (kind thenTarget) (ordinal 0))
      (authored-target "done")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase::done")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::car"))) (kind featureTyping) (ordinal 0))
      (authored-target "Car")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Car")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::driver"))) (kind featureTyping) (ordinal 0))
      (authored-target "Driver")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Driver")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::overview"))) (kind featureTyping) (ordinal 0))
      (authored-target "GeneralView")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GeneralView")))))
    (reference (id (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0))
      (authored-target "Brake")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake")))))
  )
  (relationships
    (relationship (kind succession) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind use-case-def) (name "Brake")) (anonymous (kind succession) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase::start"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind use-case-def) (name "Brake")) (anonymous (kind succession) (ordinal 0))))) (kind succession) (ordinal 0)))
    (relationship (kind thenTarget) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind use-case-def) (name "Brake")) (anonymous (kind then-continuation) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase::done"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind use-case-def) (name "Brake")) (anonymous (kind then-continuation) (ordinal 0))))) (kind thenTarget) (ordinal 0)))
    (relationship (kind typing) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::car"))) (target (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Car"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::car"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind typing) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::driver"))) (target (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Driver"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::driver"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind typing) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::overview"))) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GeneralView"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::overview"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind viewExpose) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0)))
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake"))) (target (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind use-case-def) (name "Brake")) (anonymous (kind succession) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind use-case-def) (name "Brake")) (anonymous (kind then-continuation) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake"))) (provenance implied))
    (relationship (kind succession) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind use-case-def) (name "Brake")) (anonymous (kind then-continuation) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::lightLamps"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind use-case-def) (name "Brake")) (anonymous (kind succession) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::happensBeforeLinks"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind use-case-def) (name "Brake")) (anonymous (kind then-continuation) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::happensBeforeLinks"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::car"))) (target (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake"))) (provenance implied))
    (relationship (kind redefinition) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::car"))) (target (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase::subj"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::driver"))) (target (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::driver"))) (target (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::Case::actors"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::driver"))) (target (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::driver"))) (target (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::lightLamps"))) (target (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action::subactions"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::lightLamps"))) (target (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::lightLamps"))) (target (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake"))) (provenance implied))
    (relationship (kind succession) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::lightLamps"))) (target (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::pressPedal"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::objective"))) (target (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::objective"))) (target (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::objective"))) (target (node (document "memory://snapshot/sysml.library/requirements.md") (qualified-name "Requirements::requirementChecks"))) (provenance implied))
    (relationship (kind redefinition) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::objective"))) (target (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase::obj"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::pressPedal"))) (target (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action::subactions"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::pressPedal"))) (target (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::pressPedal"))) (target (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake"))) (provenance implied))
    (relationship (kind succession) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::pressPedal"))) (target (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase::start"))) (provenance implied))
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Car"))) (target (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part"))) (provenance implied))
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Driver"))) (target (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::overview"))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::views"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::overview"))) (provenance implied))
  )
  (evaluation
  )
)
~~~
# TYPES
~~~sexpr
(types
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake")))
      (supertype (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/calculations.md") (qualified-name "Calculations::Calculation")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::Case")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Evaluation")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase")) (scopes any subclassification))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind use-case-def) (name "Brake")) (anonymous (kind succession) (ordinal 0)))))
      (featured-by (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake")))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::BinaryLink")) (source inherited) (from (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::binaryLinks"))))
      (effective-type (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::Link")) (source inherited) (from (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::links"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::HappensBefore")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::happensBeforeLinks"))))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::BinaryLink")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::Link")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::binaryLinks")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::links")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::HappensBefore")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::HappensLink")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Without")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::happensBeforeLinks")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind use-case-def) (name "Brake")) (anonymous (kind then-continuation) (ordinal 0)))))
      (featured-by (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake")))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::BinaryLink")) (source inherited) (from (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::binaryLinks"))))
      (effective-type (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::Link")) (source inherited) (from (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::links"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::HappensBefore")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::happensBeforeLinks"))))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::BinaryLink")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::Link")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::binaryLinks")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::links")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::HappensBefore")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::HappensLink")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Without")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::happensBeforeLinks")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::car")))
      (featured-by (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake")))
      (type (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Car")) (provenance authored))
      (effective-type (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Car")) (source direct))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::Case::subj"))))
      (supertype (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Car")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::Case::subj")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase::subj")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::driver")))
      (featured-by (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake")))
      (type (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Driver")) (provenance authored))
      (effective-type (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Driver")) (source direct))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (source inherited) (from (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::items"))))
      (effective-type (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (source inherited) (from (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::objects"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (source inherited) (from (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::Case::actors"))))
      (effective-type (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (source inherited) (from (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts"))))
      (supertype (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Driver")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::Case::actors")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::items")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::objects")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::lightLamps")))
      (featured-by (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake")))
      (effective-type (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (source inherited) (from (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action::subactions"))))
      (effective-type (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (source inherited) (from (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions"))))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::timeEnclosedOccurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance::enclosedPerformances"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance::subperformances"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::performances"))))
      (supertype (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action::subactions")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::timeEnclosedOccurrences")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance::enclosedPerformances")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance::subperformances")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::performances")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::objective")))
      (featured-by (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake")))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/constraints.md") (qualified-name "Constraints::ConstraintCheck")) (source inherited) (from (node (document "memory://snapshot/sysml.library/constraints.md") (qualified-name "Constraints::constraintChecks"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::BooleanEvaluation")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::booleanEvaluations"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Evaluation")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::evaluations"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::performances"))))
      (effective-type (node (document "memory://snapshot/sysml.library/requirements.md") (qualified-name "Requirements::RequirementCheck")) (source inherited) (from (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::Case::obj"))))
      (effective-type (node (document "memory://snapshot/sysml.library/requirements.md") (qualified-name "Requirements::RequirementCheck")) (source inherited) (from (node (document "memory://snapshot/sysml.library/requirements.md") (qualified-name "Requirements::requirementChecks"))))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::Case::obj")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/constraints.md") (qualified-name "Constraints::ConstraintCheck")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/constraints.md") (qualified-name "Constraints::constraintChecks")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences")) (scopes any feature))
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
      (supertype (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase::obj")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::pressPedal")))
      (featured-by (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake")))
      (effective-type (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (source inherited) (from (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action::subactions"))))
      (effective-type (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (source inherited) (from (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions"))))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::timeEnclosedOccurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance::enclosedPerformances"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance::subperformances"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::performances"))))
      (supertype (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action::subactions")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::timeEnclosedOccurrences")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance::enclosedPerformances")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance::subperformances")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::performances")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Car")))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (scopes any subclassification))
      (subtype (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::car")) (scopes any))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Driver")))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (scopes any subclassification))
      (subtype (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::driver")) (scopes any))
    )
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::overview")))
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
    (declaration (id (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 0)))))
      (featured-by (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::overview")))
    )
)
~~~
# NAVIGATION
~~~sexpr
(navigation
  (query (document "memory://snapshot/diagram_general_use_case_steps.md") (range (start 1 19) (end 1 45)) (probe (position 1 19))
    (reference (id (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (anonymous (kind import) (ordinal 0))))) (kind namespaceImport) (ordinal 0) (authored-target "StandardViewDefinitions")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_use_case_steps.md") (range (start 8 14) (end 8 19)) (probe (position 8 14))
    (reference (id (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind use-case-def) (name "Brake")) (anonymous (kind succession) (ordinal 0))))) (kind succession) (ordinal 0) (authored-target "start")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase::start")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_use_case_steps.md") (range (start 11 13) (end 11 17)) (probe (position 11 13))
    (reference (id (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind use-case-def) (name "Brake")) (anonymous (kind then-continuation) (ordinal 0))))) (kind thenTarget) (ordinal 0) (authored-target "done")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase::done")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_use_case_steps.md") (range (start 5 22) (end 5 25)) (probe (position 5 22))
    (reference (id (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::car"))) (kind featureTyping) (ordinal 0) (authored-target "Car")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Car")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_use_case_steps.md") (range (start 6 23) (end 6 29)) (probe (position 6 23))
    (reference (id (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake::driver"))) (kind featureTyping) (ordinal 0) (authored-target "Driver")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Driver")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_use_case_steps.md") (range (start 13 20) (end 13 31)) (probe (position 13 20))
    (reference (id (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::overview"))) (kind featureTyping) (ordinal 0) (authored-target "GeneralView")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GeneralView")))))
    )
  )
  (query (document "memory://snapshot/diagram_general_use_case_steps.md") (range (start 13 41) (end 13 46)) (probe (position 13 41))
    (reference (id (source (node (document "memory://snapshot/diagram_general_use_case_steps.md") (path (named (kind package) (name "Braking")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0) (authored-target "Brake")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_general_use_case_steps.md") (qualified-name "Braking::Brake")))))
    )
  )
)
~~~
# GENERATED
## diagram.json
~~~json
{
  "schemaVersion": 15,
  "modelDigest": "blake3:66e1bfd6fd12b5da95233bc0ec99d6681258251c612eaea17291a13b28a9fa4d",
  "documents": [
    {
      "uri": "memory://snapshot/diagram_general_use_case_steps.md",
      "sourceDomain": "workspace"
    },
    {
      "uri": "memory://snapshot/sysml.library/use_cases.md",
      "sourceDomain": "standard-library"
    }
  ],
  "sources": [
    {
      "document": 0,
      "range": [
        4,
        17,
        4,
        22
      ]
    },
    {
      "document": 0,
      "range": [
        5,
        16,
        5,
        19
      ]
    },
    {
      "document": 0,
      "range": [
        5,
        22,
        5,
        25
      ]
    },
    {
      "document": 0,
      "range": [
        6,
        14,
        6,
        20
      ]
    },
    {
      "document": 0,
      "range": [
        6,
        23,
        6,
        29
      ]
    },
    {
      "document": 0,
      "range": [
        8,
        8,
        8,
        20
      ]
    },
    {
      "document": 0,
      "range": [
        8,
        14,
        8,
        19
      ]
    },
    {
      "document": 0,
      "range": [
        9,
        20,
        9,
        30
      ]
    },
    {
      "document": 0,
      "range": [
        9,
        33,
        9,
        72
      ]
    },
    {
      "document": 0,
      "range": [
        10,
        20,
        10,
        30
      ]
    },
    {
      "document": 0,
      "range": [
        10,
        33,
        10,
        73
      ]
    },
    {
      "document": 0,
      "range": [
        11,
        8,
        11,
        18
      ]
    },
    {
      "document": 0,
      "range": [
        11,
        13,
        11,
        17
      ]
    },
    {
      "document": 0,
      "range": [
        13,
        9,
        13,
        17
      ]
    }
  ],
  "references": [
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Braking::Brake"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Braking::Brake::"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Braking::Brake::car"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Braking::Brake::driver"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Braking::Brake::lightLamps"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Braking::Brake::pressPedal"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Braking::Car"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Braking::Driver"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Braking::overview"
    },
    {
      "document": 1,
      "kind": "qualified-name",
      "qualifiedName": "UseCases::UseCase::done"
    },
    {
      "document": 1,
      "kind": "qualified-name",
      "qualifiedName": "UseCases::UseCase::start"
    },
    {
      "kind": "source-anchor",
      "metaclass": "SuccessionAsUsage",
      "ownerQualifiedName": "Braking::Brake",
      "source": 5,
      "sourceDomain": "workspace"
    },
    {
      "kind": "source-anchor",
      "metaclass": "SuccessionAsUsage",
      "ownerQualifiedName": "Braking::Brake",
      "source": 11,
      "sourceDomain": "workspace"
    },
    {
      "kind": "source-anchor",
      "metaclass": "Documentation",
      "ownerQualifiedName": "Braking::Brake::lightLamps",
      "source": 10,
      "sourceDomain": "workspace"
    },
    {
      "kind": "source-anchor",
      "metaclass": "Documentation",
      "ownerQualifiedName": "Braking::Brake::pressPedal",
      "source": 8,
      "sourceDomain": "workspace"
    },
    {
      "kind": "relationship",
      "ordinal": 4,
      "relationshipKind": "containment",
      "source": 0
    },
    {
      "kind": "relationship",
      "ordinal": 7,
      "relationshipKind": "containment",
      "source": 0
    },
    {
      "kind": "relationship",
      "ordinal": 0,
      "relationshipKind": "noncomposite-membership",
      "source": 0
    },
    {
      "kind": "relationship",
      "ordinal": 2,
      "relationshipKind": "noncomposite-membership",
      "source": 0
    },
    {
      "kind": "relationship",
      "ordinal": 2,
      "relationshipKind": "succession",
      "source": 1
    },
    {
      "kind": "relationship",
      "ordinal": 9,
      "relationshipKind": "thenTarget",
      "source": 1
    },
    {
      "kind": "relationship",
      "ordinal": 1,
      "relationshipKind": "case-subject",
      "source": 2
    },
    {
      "kind": "relationship",
      "ordinal": 4,
      "relationshipKind": "typing",
      "source": 2
    },
    {
      "kind": "relationship",
      "ordinal": 3,
      "relationshipKind": "case-actor",
      "source": 3
    },
    {
      "kind": "relationship",
      "ordinal": 11,
      "relationshipKind": "typing",
      "source": 3
    },
    {
      "kind": "relationship",
      "ordinal": 6,
      "relationshipKind": "containment",
      "source": 4
    },
    {
      "kind": "relationship",
      "ordinal": 8,
      "relationshipKind": "containment",
      "source": 5
    },
    {
      "kind": "relationship",
      "ordinal": 5,
      "relationshipKind": "succession",
      "source": 5
    }
  ],
  "selectedView": {
    "reference": 8,
    "kind": "general-view",
    "name": "overview",
    "source": 13
  },
  "completeness": {
    "status": "complete",
    "reasons": []
  },
  "projection": {
    "edges": [
      {
        "kind": "noncomposite-membership",
        "navigation": 5,
        "origin": 2,
        "provenance": "authored",
        "reference": 17,
        "source": 0,
        "target": 2
      },
      {
        "kind": "case-subject",
        "navigation": 1,
        "origin": 8,
        "provenance": "authored",
        "reference": 21,
        "source": 8,
        "target": 0
      },
      {
        "kind": "noncomposite-membership",
        "navigation": 11,
        "origin": 3,
        "provenance": "authored",
        "reference": 18,
        "source": 0,
        "target": 3
      },
      {
        "kind": "case-actor",
        "navigation": 3,
        "origin": 1,
        "provenance": "authored",
        "reference": 23,
        "source": 1,
        "target": 0
      },
      {
        "kind": "containment",
        "navigation": 9,
        "origin": 4,
        "provenance": "authored",
        "reference": 15,
        "source": 0,
        "target": 4
      },
      {
        "kind": "succession",
        "navigation": 9,
        "origin": 4,
        "provenance": "authored",
        "reference": 27,
        "source": 6,
        "target": 4
      },
      {
        "kind": "containment",
        "navigation": 10,
        "origin": 5,
        "provenance": "authored",
        "reference": 25,
        "source": 4,
        "target": 5
      },
      {
        "kind": "containment",
        "navigation": 7,
        "origin": 6,
        "provenance": "authored",
        "reference": 16,
        "source": 0,
        "target": 6
      },
      {
        "kind": "containment",
        "navigation": 8,
        "origin": 7,
        "provenance": "authored",
        "reference": 26,
        "source": 6,
        "target": 7
      }
    ],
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
        "compartments": [
          {
            "kind": "actions",
            "members": [
              4,
              6
            ],
            "provenance": "direct"
          }
        ],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "UseCaseDefinition",
        "multiplicity": null,
        "name": "Brake",
        "notationRole": "definition",
        "objective": "Following traffic sees the stop lamps in time, whatever the weather, the time of day and the distance to the car in front.",
        "owner": null,
        "presentationKey": "p:d269a3fcca59f07eaeb278c05faed262a7d529bb64b5c4ddde104fb5ab7f00df",
        "reference": 0,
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
        "metaclass": "PartUsage",
        "multiplicity": null,
        "name": "driver",
        "notationRole": "usage",
        "owner": 0,
        "presentationKey": "p:c319287b02b630ce568deed127729e08709894e673d026fb885831a1524c102d",
        "reference": 3,
        "source": 3,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "resolved",
          "types": [
            {
              "label": "Driver",
              "reference": 7
            }
          ]
        }
      },
      {
        "compartments": [],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "SuccessionAsUsage",
        "multiplicity": null,
        "name": null,
        "notationRole": "unsupported",
        "owner": 0,
        "presentationKey": "p:4db4e42a18d5d035fdd1b3502f042fa41b7aea4ac848c12a21f576f0e8e127de",
        "reference": 11,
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
        "metaclass": "SuccessionAsUsage",
        "multiplicity": null,
        "name": null,
        "notationRole": "unsupported",
        "owner": 0,
        "presentationKey": "p:6e89013b825b28ca3f2b4ffe670017b9d4b6315602eae566196ae2deb1bff8a7",
        "reference": 12,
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
        "documentation": "The car lights the stop lamps.",
        "featureDirection": null,
        "metaclass": "ActionUsage",
        "multiplicity": null,
        "name": "lightLamps",
        "notationRole": "usage",
        "owner": 0,
        "presentationKey": "p:82ec7d248ff17da1f650cade9e5ec3105d9b0a40d0c5bf2bbc7d7aedf38ffcd0",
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
        "metaclass": "Documentation",
        "multiplicity": null,
        "name": null,
        "notationRole": "annotation",
        "owner": 4,
        "presentationKey": "p:3b80cfc9a2661abb788c110c1595d3c44e11262cd2e0847383db9e6bb0daf722",
        "reference": 13,
        "source": 10,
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
        "documentation": "The driver presses the pedal.",
        "featureDirection": null,
        "metaclass": "ActionUsage",
        "multiplicity": null,
        "name": "pressPedal",
        "notationRole": "usage",
        "owner": 0,
        "presentationKey": "p:dae42a72d5ae90d96b5ef44a0fb90896744b9b47d8afb66af2d5c9713d29bf47",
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
        "metaclass": "Documentation",
        "multiplicity": null,
        "name": null,
        "notationRole": "annotation",
        "owner": 6,
        "presentationKey": "p:43142973ac2a936a2c15e581c7730b779a51512890e75e7cfeddb15fdb096224",
        "reference": 14,
        "source": 8,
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
        "metaclass": "ReferenceUsage",
        "multiplicity": null,
        "name": "car",
        "notationRole": "reference-usage",
        "owner": 0,
        "presentationKey": "p:35f9d6d4633a3af80e595042fbc746ee2de61b2272b02acc1e22c0ec863d48a9",
        "reference": 2,
        "source": 1,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "resolved",
          "types": [
            {
              "label": "Car",
              "reference": 6
            }
          ]
        }
      }
    ],
    "relationships": [
      {
        "kind": "succession",
        "navigation": 6,
        "provenance": "authored",
        "reference": 19,
        "source": 2,
        "target": {
          "reference": 10,
          "status": "resolved"
        }
      },
      {
        "kind": "typing",
        "navigation": 2,
        "provenance": "authored",
        "reference": 22,
        "source": 8,
        "target": {
          "reference": 6,
          "status": "resolved"
        }
      },
      {
        "kind": "thenTarget",
        "navigation": 12,
        "provenance": "authored",
        "reference": 20,
        "source": 3,
        "target": {
          "reference": 9,
          "status": "resolved"
        }
      },
      {
        "kind": "typing",
        "navigation": 4,
        "provenance": "authored",
        "reference": 24,
        "source": 1,
        "target": {
          "reference": 7,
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
