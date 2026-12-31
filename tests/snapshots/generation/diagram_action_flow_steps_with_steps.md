# META
~~~ini
description=Action flow view projects the steps inside steps; how many levels are drawn is up to the renderer
type=generate
libraries=standard
plugin=native:diagram
viewKind=action-flow-view
viewDocument=diagram_action_flow_steps_with_steps.md
viewQualifiedName=Steps::overview
~~~
# SOURCE
~~~sysml
package Steps {
    private import StandardViewDefinitions::*;
    item def Signal;
    action def Inner {
        in input : Signal;
        out output : Signal;
        action a1 { out made : Signal; }
        then action a2;
        flow from a1.made to output;
    }
    action def Chain {
        action s1 : Inner;
        then action s2 : Inner;
        then action s3 : Inner;
        flow from s1.output to s2.input;
        flow from s1.a1.made to s3.input;
    }
    view overview : ActionFlowView { expose Chain; }
}
~~~
# DIAGNOSTICS
~~~sexpr
(fixture-diagnostics
  (document "memory://snapshot/diagram_action_flow_steps_with_steps.md"
    (diagnostics
    )
  )
)
~~~
# SMG
~~~sexpr
(semantic-model
  (publication (phase resolved) (completeness complete) (has-evaluation true) (source-digest "blake3:474692c6c2ba257663761a7450dd7552cb948601be9477116a7718474742efaf") (admitted (standard-library 94)))
  (declarations
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps"))) (kind package) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (anonymous (kind import) (ordinal 0))))) (kind import) (membership (kind import) (visibility private)) (authored (membership (kind import) (visibility private)) (relationships (namespaceImport (reference "StandardViewDefinitions") (import (shape namespace) (recursive false))))))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain"))) (kind action-def) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0))))) (kind flow) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (flowSource (reference "s1::output")) (flowTarget (reference "s2::input")))))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1))))) (kind flow) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (flowSource (reference "s1::a1::made")) (flowTarget (reference "s3::input")))))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 0))))) (kind flow-end) (membership (kind feature) (visibility default)) (facts (positional-end 0)))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 1))))) (kind flow-end) (membership (kind feature) (visibility default)) (facts (positional-end 1)))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1)) (anonymous (kind flow-end) (ordinal 0))))) (kind flow-end) (membership (kind feature) (visibility default)) (facts (positional-end 0)))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1)) (anonymous (kind flow-end) (ordinal 1))))) (kind flow-end) (membership (kind feature) (visibility default)) (facts (positional-end 1)))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 0)) (anonymous (kind kerml-feature) (ordinal 0))))) (kind kerml-feature) (membership (kind feature) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 1)) (anonymous (kind kerml-feature) (ordinal 0))))) (kind kerml-feature) (membership (kind feature) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1)) (anonymous (kind flow-end) (ordinal 0)) (anonymous (kind kerml-feature) (ordinal 0))))) (kind kerml-feature) (membership (kind feature) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1)) (anonymous (kind flow-end) (ordinal 1)) (anonymous (kind kerml-feature) (ordinal 0))))) (kind kerml-feature) (membership (kind feature) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s1"))) (kind action) (membership (kind feature) (visibility default)) (facts (modifiers composite)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "Inner")))))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s2"))) (kind action) (membership (kind feature) (visibility default)) (facts (modifiers composite)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "Inner")))))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s3"))) (kind action) (membership (kind feature) (visibility default)) (facts (modifiers composite)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "Inner")))))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner"))) (kind action-def) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0))))) (kind flow) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (flowSource (reference "a1::made")) (flowTarget (reference "output")))))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 0))))) (kind flow-end) (membership (kind feature) (visibility default)) (facts (positional-end 0)))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 1))))) (kind flow-end) (membership (kind feature) (visibility default)) (facts (positional-end 1)))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 0)) (anonymous (kind kerml-feature) (ordinal 0))))) (kind kerml-feature) (membership (kind feature) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 1)) (anonymous (kind kerml-feature) (ordinal 0))))) (kind kerml-feature) (membership (kind feature) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a1"))) (kind action) (membership (kind feature) (visibility default)) (facts (modifiers composite)))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a1::made"))) (kind parameter) (membership (kind feature) (visibility default)) (facts (direction out)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "Signal") (direction out)))))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a2"))) (kind action) (membership (kind feature) (visibility default)) (facts (modifiers composite)))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::input"))) (kind parameter) (membership (kind feature) (visibility default)) (facts (direction in)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "Signal") (direction in)))))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::output"))) (kind parameter) (membership (kind feature) (visibility default)) (facts (direction out)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "Signal") (direction out)))))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Signal"))) (kind item-def) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::overview"))) (kind view) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "ActionFlowView")))))
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 0))))) (kind expose) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (viewExpose (reference "Chain")))))
  )
  (references
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (anonymous (kind import) (ordinal 0))))) (kind namespaceImport) (ordinal 0))
      (authored-target "StandardViewDefinitions")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions")))))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0))))) (kind flowSource) (ordinal 0))
      (authored-target "s1::output")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::output")))))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1))))) (kind flowSource) (ordinal 0))
      (authored-target "s1::a1::made")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a1::made")))))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0))))) (kind flowTarget) (ordinal 0))
      (authored-target "s2::input")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::input")))))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1))))) (kind flowTarget) (ordinal 0))
      (authored-target "s3::input")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::input")))))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s1"))) (kind featureTyping) (ordinal 0))
      (authored-target "Inner")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner")))))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s2"))) (kind featureTyping) (ordinal 0))
      (authored-target "Inner")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner")))))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s3"))) (kind featureTyping) (ordinal 0))
      (authored-target "Inner")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner")))))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0))))) (kind flowSource) (ordinal 0))
      (authored-target "a1::made")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a1::made")))))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0))))) (kind flowTarget) (ordinal 0))
      (authored-target "output")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::output")))))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a1::made"))) (kind featureTyping) (ordinal 0))
      (authored-target "Signal")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Signal")))))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::input"))) (kind featureTyping) (ordinal 0))
      (authored-target "Signal")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Signal")))))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::output"))) (kind featureTyping) (ordinal 0))
      (authored-target "Signal")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Signal")))))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::overview"))) (kind featureTyping) (ordinal 0))
      (authored-target "ActionFlowView")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::ActionFlowView")))))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0))
      (authored-target "Chain")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain")))))
  )
  (relationships
    (relationship (kind flowSource) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::output"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0))))) (kind flowSource) (ordinal 0)))
    (relationship (kind flowSource) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1))))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a1::made"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1))))) (kind flowSource) (ordinal 0)))
    (relationship (kind flowTarget) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::input"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0))))) (kind flowTarget) (ordinal 0)))
    (relationship (kind flowTarget) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1))))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::input"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1))))) (kind flowTarget) (ordinal 0)))
    (relationship (kind typing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s1"))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s1"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind typing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s2"))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s2"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind typing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s3"))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s3"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind flowSource) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a1::made"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0))))) (kind flowSource) (ordinal 0)))
    (relationship (kind flowTarget) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::output"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0))))) (kind flowTarget) (ordinal 0)))
    (relationship (kind typing) (direction out) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a1::made"))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Signal"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a1::made"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind typing) (direction in) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::input"))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Signal"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::input"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind typing) (direction out) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::output"))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Signal"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::output"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind typing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::overview"))) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::ActionFlowView"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::overview"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind viewExpose) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0)))
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain"))) (target (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::flows"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1))))) (target (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::flows"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::messages"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1))))) (target (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::messages"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1))))) (target (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1))))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::flowTransfers"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1))))) (target (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::flowTransfers"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::transfers"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1))))) (target (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::transfers"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0))))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 1))))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0))))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1)) (anonymous (kind flow-end) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1))))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1)) (anonymous (kind flow-end) (ordinal 1))))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1))))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 0)) (anonymous (kind kerml-feature) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 1)) (anonymous (kind kerml-feature) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1)) (anonymous (kind flow-end) (ordinal 0)) (anonymous (kind kerml-feature) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1)) (anonymous (kind flow-end) (ordinal 1)) (anonymous (kind kerml-feature) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 0)) (anonymous (kind kerml-feature) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 0))))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 1)) (anonymous (kind kerml-feature) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 1))))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1)) (anonymous (kind flow-end) (ordinal 0)) (anonymous (kind kerml-feature) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1)) (anonymous (kind flow-end) (ordinal 0))))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1)) (anonymous (kind flow-end) (ordinal 1)) (anonymous (kind kerml-feature) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1)) (anonymous (kind flow-end) (ordinal 1))))) (provenance implied))
    (relationship (kind redefinition) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 0)) (anonymous (kind kerml-feature) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::Transfer::source::sourceOutput"))) (provenance implied))
    (relationship (kind redefinition) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1)) (anonymous (kind flow-end) (ordinal 0)) (anonymous (kind kerml-feature) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::Transfer::source::sourceOutput"))) (provenance implied))
    (relationship (kind redefinition) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 1)) (anonymous (kind kerml-feature) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::Transfer::target::targetInput"))) (provenance implied))
    (relationship (kind redefinition) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1)) (anonymous (kind flow-end) (ordinal 1)) (anonymous (kind kerml-feature) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::Transfer::target::targetInput"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s1"))) (target (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action::subactions"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s1"))) (target (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s1"))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s2"))) (target (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action::subactions"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s2"))) (target (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s2"))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain"))) (provenance implied))
    (relationship (kind succession) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s2"))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s1"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s3"))) (target (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action::subactions"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s3"))) (target (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s3"))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain"))) (provenance implied))
    (relationship (kind succession) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s3"))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s2"))) (provenance implied))
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner"))) (target (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::flows"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::messages"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::flowTransfers"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::transfers"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0))))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 1))))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0))))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 0)) (anonymous (kind kerml-feature) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 1)) (anonymous (kind kerml-feature) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 0)) (anonymous (kind kerml-feature) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 0))))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 1)) (anonymous (kind kerml-feature) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 1))))) (provenance implied))
    (relationship (kind redefinition) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 0)) (anonymous (kind kerml-feature) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::Transfer::source::sourceOutput"))) (provenance implied))
    (relationship (kind redefinition) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 1)) (anonymous (kind kerml-feature) (ordinal 0))))) (target (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::Transfer::target::targetInput"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a1"))) (target (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action::subactions"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a1"))) (target (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a1"))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a1::made"))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a1"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a2"))) (target (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action::subactions"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a2"))) (target (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a2"))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner"))) (provenance implied))
    (relationship (kind succession) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a2"))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a1"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::input"))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::output"))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner"))) (provenance implied))
    (relationship (kind specialization) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Signal"))) (target (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::overview"))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::views"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 0))))) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::overview"))) (provenance implied))
  )
  (evaluation
  )
)
~~~
# TYPES
~~~sexpr
(types
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain")))
      (supertype (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (scopes any subclassification))
    )
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0)))))
      (positional-ends (authored 2) (effective 2))
      (featured-by (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain")))
      (effective-type (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (source inherited) (from (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions"))))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::Flow")) (source inherited) (from (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::flows"))))
      (effective-type (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::Message")) (source inherited) (from (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::messages"))))
      (effective-type (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::BinaryLink")) (source inherited) (from (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::binaryLinks"))))
      (effective-type (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::Link")) (source inherited) (from (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::links"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::performances"))))
      (effective-type (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::FlowTransfer")) (source inherited) (from (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::flowTransfers"))))
      (effective-type (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::Transfer")) (source inherited) (from (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::transfers"))))
      (supertype (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::Flow")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::Message")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::MessageAction")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::flows")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::messages")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::BinaryLink")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::Link")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::binaryLinks")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::links")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::performances")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::FlowTransfer")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::Transfer")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::flowTransfers")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::transfers")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1)))))
      (positional-ends (authored 2) (effective 2))
      (featured-by (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain")))
      (effective-type (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (source inherited) (from (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions"))))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::Flow")) (source inherited) (from (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::flows"))))
      (effective-type (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::Message")) (source inherited) (from (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::messages"))))
      (effective-type (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::BinaryLink")) (source inherited) (from (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::binaryLinks"))))
      (effective-type (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::Link")) (source inherited) (from (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::links"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::performances"))))
      (effective-type (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::FlowTransfer")) (source inherited) (from (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::flowTransfers"))))
      (effective-type (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::Transfer")) (source inherited) (from (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::transfers"))))
      (supertype (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::Flow")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::Message")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::MessageAction")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::flows")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::messages")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::BinaryLink")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::Link")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::binaryLinks")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::links")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::performances")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::FlowTransfer")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::Transfer")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::flowTransfers")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::transfers")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 0)))))
      (featured-by (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0)))))
    )
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 1)))))
      (featured-by (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0)))))
    )
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1)) (anonymous (kind flow-end) (ordinal 0)))))
      (featured-by (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1)))))
    )
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1)) (anonymous (kind flow-end) (ordinal 1)))))
      (featured-by (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1)))))
    )
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 0)) (anonymous (kind kerml-feature) (ordinal 0)))))
      (featured-by (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 0)))))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::Transfer::source::sourceOutput"))))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::Transfer::source::sourceOutput")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 1)) (anonymous (kind kerml-feature) (ordinal 0)))))
      (featured-by (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 1)))))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::Transfer::target::targetInput"))))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::Transfer::target::targetInput")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1)) (anonymous (kind flow-end) (ordinal 0)) (anonymous (kind kerml-feature) (ordinal 0)))))
      (featured-by (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1)) (anonymous (kind flow-end) (ordinal 0)))))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::Transfer::source::sourceOutput"))))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::Transfer::source::sourceOutput")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1)) (anonymous (kind flow-end) (ordinal 1)) (anonymous (kind kerml-feature) (ordinal 0)))))
      (featured-by (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1)) (anonymous (kind flow-end) (ordinal 1)))))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::Transfer::target::targetInput"))))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::Transfer::target::targetInput")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s1")))
      (featured-by (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain")))
      (type (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner")) (provenance authored))
      (effective-type (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner")) (source direct))
      (effective-type (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (source inherited) (from (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action::subactions"))))
      (effective-type (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (source inherited) (from (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions"))))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::timeEnclosedOccurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance::enclosedPerformances"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance::subperformances"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::performances"))))
      (supertype (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner")) (scopes any))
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
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s2")))
      (featured-by (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain")))
      (type (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner")) (provenance authored))
      (effective-type (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner")) (source direct))
      (effective-type (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (source inherited) (from (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action::subactions"))))
      (effective-type (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (source inherited) (from (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions"))))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::timeEnclosedOccurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance::enclosedPerformances"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance::subperformances"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::performances"))))
      (supertype (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner")) (scopes any))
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
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s3")))
      (featured-by (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain")))
      (type (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner")) (provenance authored))
      (effective-type (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner")) (source direct))
      (effective-type (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (source inherited) (from (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action::subactions"))))
      (effective-type (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (source inherited) (from (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions"))))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::timeEnclosedOccurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance::enclosedPerformances"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance::subperformances"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::performances"))))
      (supertype (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner")) (scopes any))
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
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner")))
      (supertype (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (scopes any subclassification))
      (subtype (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s1")) (scopes any))
      (subtype (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s2")) (scopes any))
      (subtype (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s3")) (scopes any))
    )
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0)))))
      (positional-ends (authored 2) (effective 2))
      (featured-by (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner")))
      (effective-type (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (source inherited) (from (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions"))))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::Flow")) (source inherited) (from (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::flows"))))
      (effective-type (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::Message")) (source inherited) (from (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::messages"))))
      (effective-type (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::BinaryLink")) (source inherited) (from (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::binaryLinks"))))
      (effective-type (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::Link")) (source inherited) (from (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::links"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::performances"))))
      (effective-type (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::FlowTransfer")) (source inherited) (from (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::flowTransfers"))))
      (effective-type (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::Transfer")) (source inherited) (from (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::transfers"))))
      (supertype (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::Flow")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::Message")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::MessageAction")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::flows")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/flows.md") (qualified-name "Flows::messages")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::BinaryLink")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::Link")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::binaryLinks")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/links.md") (qualified-name "Links::links")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::performances")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::FlowTransfer")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::Transfer")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::flowTransfers")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::transfers")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 0)))))
      (featured-by (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0)))))
    )
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 1)))))
      (featured-by (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0)))))
    )
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 0)) (anonymous (kind kerml-feature) (ordinal 0)))))
      (featured-by (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 0)))))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::Transfer::source::sourceOutput"))))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::Transfer::source::sourceOutput")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 1)) (anonymous (kind kerml-feature) (ordinal 0)))))
      (featured-by (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0)) (anonymous (kind flow-end) (ordinal 1)))))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::Transfer::target::targetInput"))))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/transfers.md") (qualified-name "Transfers::Transfer::target::targetInput")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a1")))
      (featured-by (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner")))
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
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a1::made")))
      (featured-by (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a1")))
      (type (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Signal")) (provenance authored))
      (effective-type (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Signal")) (source direct))
      (supertype (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Signal")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any))
    )
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a2")))
      (featured-by (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner")))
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
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::input")))
      (featured-by (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner")))
      (type (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Signal")) (provenance authored))
      (effective-type (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Signal")) (source direct))
      (supertype (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Signal")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any))
    )
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::output")))
      (featured-by (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner")))
      (type (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Signal")) (provenance authored))
      (effective-type (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Signal")) (source direct))
      (supertype (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Signal")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any))
    )
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Signal")))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any subclassification))
      (subtype (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a1::made")) (scopes any))
      (subtype (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::input")) (scopes any))
      (subtype (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::output")) (scopes any))
    )
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::overview")))
      (type (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::ActionFlowView")) (provenance authored))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (source inherited) (from (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::items"))))
      (effective-type (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (source inherited) (from (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::objects"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (source inherited) (from (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts"))))
      (effective-type (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::ActionFlowView")) (source direct))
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
      (supertype (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::ActionFlowView")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::InterconnectionView")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::View")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::views")) (scopes any feature))
    )
    (declaration (id (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 0)))))
      (featured-by (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::overview")))
    )
)
~~~
# NAVIGATION
~~~sexpr
(navigation
  (query (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (range (start 1 19) (end 1 45)) (probe (position 1 19))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (anonymous (kind import) (ordinal 0))))) (kind namespaceImport) (ordinal 0) (authored-target "StandardViewDefinitions")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions")))))
    )
  )
  (query (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (range (start 14 18) (end 14 27)) (probe (position 14 18))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0))))) (kind flowSource) (ordinal 0) (authored-target "s1::output")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::output")))))
    )
  )
  (query (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (range (start 15 18) (end 15 28)) (probe (position 15 18))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1))))) (kind flowSource) (ordinal 0) (authored-target "s1::a1::made")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a1::made")))))
    )
  )
  (query (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (range (start 14 31) (end 14 39)) (probe (position 14 31))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 0))))) (kind flowTarget) (ordinal 0) (authored-target "s2::input")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::input")))))
    )
  )
  (query (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (range (start 15 32) (end 15 40)) (probe (position 15 32))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Chain")) (anonymous (kind flow) (ordinal 1))))) (kind flowTarget) (ordinal 0) (authored-target "s3::input")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::input")))))
    )
  )
  (query (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (range (start 11 20) (end 11 25)) (probe (position 11 20))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s1"))) (kind featureTyping) (ordinal 0) (authored-target "Inner")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner")))))
    )
  )
  (query (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (range (start 12 25) (end 12 30)) (probe (position 12 25))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s2"))) (kind featureTyping) (ordinal 0) (authored-target "Inner")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner")))))
    )
  )
  (query (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (range (start 13 25) (end 13 30)) (probe (position 13 25))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain::s3"))) (kind featureTyping) (ordinal 0) (authored-target "Inner")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner")))))
    )
  )
  (query (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (range (start 8 18) (end 8 25)) (probe (position 8 18))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0))))) (kind flowSource) (ordinal 0) (authored-target "a1::made")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a1::made")))))
    )
  )
  (query (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (range (start 8 29) (end 8 35)) (probe (position 8 29))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind action-def) (name "Inner")) (anonymous (kind flow) (ordinal 0))))) (kind flowTarget) (ordinal 0) (authored-target "output")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::output")))))
    )
  )
  (query (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (range (start 6 31) (end 6 37)) (probe (position 6 31))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::a1::made"))) (kind featureTyping) (ordinal 0) (authored-target "Signal")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Signal")))))
    )
  )
  (query (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (range (start 4 19) (end 4 25)) (probe (position 4 19))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::input"))) (kind featureTyping) (ordinal 0) (authored-target "Signal")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Signal")))))
    )
  )
  (query (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (range (start 5 21) (end 5 27)) (probe (position 5 21))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Inner::output"))) (kind featureTyping) (ordinal 0) (authored-target "Signal")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Signal")))))
    )
  )
  (query (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (range (start 17 20) (end 17 34)) (probe (position 17 20))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::overview"))) (kind featureTyping) (ordinal 0) (authored-target "ActionFlowView")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::ActionFlowView")))))
    )
  )
  (query (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (range (start 17 44) (end 17 49)) (probe (position 17 44))
    (reference (id (source (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (path (named (kind package) (name "Steps")) (named (kind view) (name "overview")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0) (authored-target "Chain")
      (outcome (status resolved) (target (node (document "memory://snapshot/diagram_action_flow_steps_with_steps.md") (qualified-name "Steps::Chain")))))
    )
  )
)
~~~
# GENERATED
## diagram.json
~~~json
{
  "schemaVersion": 15,
  "modelDigest": "blake3:6f73529ed4b84a5c8acc6f41ded207e011ce73574db12e4571e3acaba534d54a",
  "documents": [
    {
      "uri": "memory://snapshot/diagram_action_flow_steps_with_steps.md",
      "sourceDomain": "workspace"
    }
  ],
  "sources": [
    {
      "document": 0,
      "range": [
        4,
        11,
        4,
        16
      ]
    },
    {
      "document": 0,
      "range": [
        4,
        19,
        4,
        25
      ]
    },
    {
      "document": 0,
      "range": [
        5,
        12,
        5,
        18
      ]
    },
    {
      "document": 0,
      "range": [
        5,
        21,
        5,
        27
      ]
    },
    {
      "document": 0,
      "range": [
        6,
        15,
        6,
        17
      ]
    },
    {
      "document": 0,
      "range": [
        6,
        24,
        6,
        28
      ]
    },
    {
      "document": 0,
      "range": [
        6,
        31,
        6,
        37
      ]
    },
    {
      "document": 0,
      "range": [
        7,
        20,
        7,
        22
      ]
    },
    {
      "document": 0,
      "range": [
        8,
        8,
        8,
        36
      ]
    },
    {
      "document": 0,
      "range": [
        8,
        18,
        8,
        25
      ]
    },
    {
      "document": 0,
      "range": [
        8,
        29,
        8,
        35
      ]
    },
    {
      "document": 0,
      "range": [
        10,
        15,
        10,
        20
      ]
    },
    {
      "document": 0,
      "range": [
        11,
        15,
        11,
        17
      ]
    },
    {
      "document": 0,
      "range": [
        11,
        20,
        11,
        25
      ]
    },
    {
      "document": 0,
      "range": [
        12,
        20,
        12,
        22
      ]
    },
    {
      "document": 0,
      "range": [
        12,
        25,
        12,
        30
      ]
    },
    {
      "document": 0,
      "range": [
        13,
        20,
        13,
        22
      ]
    },
    {
      "document": 0,
      "range": [
        13,
        25,
        13,
        30
      ]
    },
    {
      "document": 0,
      "range": [
        14,
        8,
        14,
        40
      ]
    },
    {
      "document": 0,
      "range": [
        14,
        18,
        14,
        27
      ]
    },
    {
      "document": 0,
      "range": [
        14,
        31,
        14,
        39
      ]
    },
    {
      "document": 0,
      "range": [
        15,
        8,
        15,
        41
      ]
    },
    {
      "document": 0,
      "range": [
        15,
        18,
        15,
        28
      ]
    },
    {
      "document": 0,
      "range": [
        15,
        32,
        15,
        40
      ]
    },
    {
      "document": 0,
      "range": [
        17,
        9,
        17,
        17
      ]
    }
  ],
  "references": [
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Steps::Chain"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Steps::Chain::"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Steps::Chain::::"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Steps::Chain::s1"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Steps::Chain::s2"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Steps::Chain::s3"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Steps::Inner"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Steps::Inner::"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Steps::Inner::::"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Steps::Inner::a1"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Steps::Inner::a1::made"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Steps::Inner::a2"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Steps::Inner::input"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Steps::Inner::output"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Steps::Signal"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "Steps::overview"
    },
    {
      "kind": "source-anchor",
      "metaclass": "FlowUsage",
      "ownerQualifiedName": "Steps::Chain",
      "source": 18,
      "sourceDomain": "workspace"
    },
    {
      "kind": "source-anchor",
      "metaclass": "FlowUsage",
      "ownerQualifiedName": "Steps::Chain",
      "source": 21,
      "sourceDomain": "workspace"
    },
    {
      "kind": "source-anchor",
      "metaclass": "FlowEnd",
      "ownerQualifiedName": "Steps::Chain::",
      "source": 19,
      "sourceDomain": "workspace"
    },
    {
      "kind": "source-anchor",
      "metaclass": "FlowEnd",
      "ownerQualifiedName": "Steps::Chain::",
      "source": 20,
      "sourceDomain": "workspace"
    },
    {
      "kind": "source-anchor",
      "metaclass": "FlowEnd",
      "ownerQualifiedName": "Steps::Chain::",
      "source": 22,
      "sourceDomain": "workspace"
    },
    {
      "kind": "source-anchor",
      "metaclass": "FlowEnd",
      "ownerQualifiedName": "Steps::Chain::",
      "source": 23,
      "sourceDomain": "workspace"
    },
    {
      "kind": "source-anchor",
      "metaclass": "Feature",
      "ownerQualifiedName": "Steps::Chain::::",
      "source": 19,
      "sourceDomain": "workspace"
    },
    {
      "kind": "source-anchor",
      "metaclass": "Feature",
      "ownerQualifiedName": "Steps::Chain::::",
      "source": 20,
      "sourceDomain": "workspace"
    },
    {
      "kind": "source-anchor",
      "metaclass": "Feature",
      "ownerQualifiedName": "Steps::Chain::::",
      "source": 22,
      "sourceDomain": "workspace"
    },
    {
      "kind": "source-anchor",
      "metaclass": "Feature",
      "ownerQualifiedName": "Steps::Chain::::",
      "source": 23,
      "sourceDomain": "workspace"
    },
    {
      "kind": "source-anchor",
      "metaclass": "FlowUsage",
      "ownerQualifiedName": "Steps::Inner",
      "source": 8,
      "sourceDomain": "workspace"
    },
    {
      "kind": "source-anchor",
      "metaclass": "FlowEnd",
      "ownerQualifiedName": "Steps::Inner::",
      "source": 9,
      "sourceDomain": "workspace"
    },
    {
      "kind": "source-anchor",
      "metaclass": "FlowEnd",
      "ownerQualifiedName": "Steps::Inner::",
      "source": 10,
      "sourceDomain": "workspace"
    },
    {
      "kind": "source-anchor",
      "metaclass": "Feature",
      "ownerQualifiedName": "Steps::Inner::::",
      "source": 9,
      "sourceDomain": "workspace"
    },
    {
      "kind": "source-anchor",
      "metaclass": "Feature",
      "ownerQualifiedName": "Steps::Inner::::",
      "source": 10,
      "sourceDomain": "workspace"
    },
    {
      "kind": "relationship",
      "ordinal": 0,
      "relationshipKind": "containment",
      "source": 0
    },
    {
      "kind": "relationship",
      "ordinal": 6,
      "relationshipKind": "containment",
      "source": 0
    },
    {
      "kind": "relationship",
      "ordinal": 12,
      "relationshipKind": "containment",
      "source": 0
    },
    {
      "kind": "relationship",
      "ordinal": 25,
      "relationshipKind": "containment",
      "source": 0
    },
    {
      "kind": "relationship",
      "ordinal": 39,
      "relationshipKind": "containment",
      "source": 0
    },
    {
      "kind": "relationship",
      "ordinal": 2,
      "relationshipKind": "containment",
      "source": 1
    },
    {
      "kind": "relationship",
      "ordinal": 4,
      "relationshipKind": "containment",
      "source": 1
    },
    {
      "kind": "relationship",
      "ordinal": 8,
      "relationshipKind": "containment",
      "source": 1
    },
    {
      "kind": "relationship",
      "ordinal": 10,
      "relationshipKind": "containment",
      "source": 1
    },
    {
      "kind": "relationship",
      "ordinal": 1,
      "relationshipKind": "flowSource",
      "source": 1
    },
    {
      "kind": "relationship",
      "ordinal": 17,
      "relationshipKind": "flowSource",
      "source": 1
    },
    {
      "kind": "relationship",
      "ordinal": 2,
      "relationshipKind": "flowTarget",
      "source": 1
    },
    {
      "kind": "relationship",
      "ordinal": 18,
      "relationshipKind": "flowTarget",
      "source": 1
    },
    {
      "kind": "relationship",
      "ordinal": 3,
      "relationshipKind": "containment",
      "source": 2
    },
    {
      "kind": "relationship",
      "ordinal": 5,
      "relationshipKind": "containment",
      "source": 2
    },
    {
      "kind": "relationship",
      "ordinal": 9,
      "relationshipKind": "containment",
      "source": 2
    },
    {
      "kind": "relationship",
      "ordinal": 11,
      "relationshipKind": "containment",
      "source": 2
    },
    {
      "kind": "relationship",
      "ordinal": 13,
      "relationshipKind": "containment",
      "source": 3
    },
    {
      "kind": "relationship",
      "ordinal": 19,
      "relationshipKind": "containment",
      "source": 3
    },
    {
      "kind": "relationship",
      "ordinal": 21,
      "relationshipKind": "containment",
      "source": 3
    },
    {
      "kind": "relationship",
      "ordinal": 23,
      "relationshipKind": "containment",
      "source": 3
    },
    {
      "kind": "relationship",
      "ordinal": 24,
      "relationshipKind": "containment",
      "source": 3
    },
    {
      "kind": "relationship",
      "ordinal": 26,
      "relationshipKind": "succession",
      "source": 3
    },
    {
      "kind": "relationship",
      "ordinal": 33,
      "relationshipKind": "typing",
      "source": 3
    },
    {
      "kind": "relationship",
      "ordinal": 27,
      "relationshipKind": "containment",
      "source": 4
    },
    {
      "kind": "relationship",
      "ordinal": 33,
      "relationshipKind": "containment",
      "source": 4
    },
    {
      "kind": "relationship",
      "ordinal": 35,
      "relationshipKind": "containment",
      "source": 4
    },
    {
      "kind": "relationship",
      "ordinal": 37,
      "relationshipKind": "containment",
      "source": 4
    },
    {
      "kind": "relationship",
      "ordinal": 38,
      "relationshipKind": "containment",
      "source": 4
    },
    {
      "kind": "relationship",
      "ordinal": 40,
      "relationshipKind": "succession",
      "source": 4
    },
    {
      "kind": "relationship",
      "ordinal": 66,
      "relationshipKind": "typing",
      "source": 4
    },
    {
      "kind": "relationship",
      "ordinal": 41,
      "relationshipKind": "containment",
      "source": 5
    },
    {
      "kind": "relationship",
      "ordinal": 47,
      "relationshipKind": "containment",
      "source": 5
    },
    {
      "kind": "relationship",
      "ordinal": 49,
      "relationshipKind": "containment",
      "source": 5
    },
    {
      "kind": "relationship",
      "ordinal": 51,
      "relationshipKind": "containment",
      "source": 5
    },
    {
      "kind": "relationship",
      "ordinal": 52,
      "relationshipKind": "containment",
      "source": 5
    },
    {
      "kind": "relationship",
      "ordinal": 100,
      "relationshipKind": "typing",
      "source": 5
    },
    {
      "kind": "relationship",
      "ordinal": 15,
      "relationshipKind": "containment",
      "source": 7
    },
    {
      "kind": "relationship",
      "ordinal": 17,
      "relationshipKind": "containment",
      "source": 7
    },
    {
      "kind": "relationship",
      "ordinal": 29,
      "relationshipKind": "containment",
      "source": 7
    },
    {
      "kind": "relationship",
      "ordinal": 31,
      "relationshipKind": "containment",
      "source": 7
    },
    {
      "kind": "relationship",
      "ordinal": 43,
      "relationshipKind": "containment",
      "source": 7
    },
    {
      "kind": "relationship",
      "ordinal": 45,
      "relationshipKind": "containment",
      "source": 7
    },
    {
      "kind": "relationship",
      "ordinal": 37,
      "relationshipKind": "flowSource",
      "source": 7
    },
    {
      "kind": "relationship",
      "ordinal": 71,
      "relationshipKind": "flowSource",
      "source": 7
    },
    {
      "kind": "relationship",
      "ordinal": 105,
      "relationshipKind": "flowSource",
      "source": 7
    },
    {
      "kind": "relationship",
      "ordinal": 38,
      "relationshipKind": "flowTarget",
      "source": 7
    },
    {
      "kind": "relationship",
      "ordinal": 72,
      "relationshipKind": "flowTarget",
      "source": 7
    },
    {
      "kind": "relationship",
      "ordinal": 106,
      "relationshipKind": "flowTarget",
      "source": 7
    },
    {
      "kind": "relationship",
      "ordinal": 16,
      "relationshipKind": "containment",
      "source": 8
    },
    {
      "kind": "relationship",
      "ordinal": 18,
      "relationshipKind": "containment",
      "source": 8
    },
    {
      "kind": "relationship",
      "ordinal": 30,
      "relationshipKind": "containment",
      "source": 8
    },
    {
      "kind": "relationship",
      "ordinal": 32,
      "relationshipKind": "containment",
      "source": 8
    },
    {
      "kind": "relationship",
      "ordinal": 44,
      "relationshipKind": "containment",
      "source": 8
    },
    {
      "kind": "relationship",
      "ordinal": 46,
      "relationshipKind": "containment",
      "source": 8
    },
    {
      "kind": "relationship",
      "ordinal": 20,
      "relationshipKind": "containment",
      "source": 9
    },
    {
      "kind": "relationship",
      "ordinal": 34,
      "relationshipKind": "containment",
      "source": 9
    },
    {
      "kind": "relationship",
      "ordinal": 48,
      "relationshipKind": "containment",
      "source": 9
    },
    {
      "kind": "relationship",
      "ordinal": 22,
      "relationshipKind": "succession",
      "source": 9
    },
    {
      "kind": "relationship",
      "ordinal": 36,
      "relationshipKind": "succession",
      "source": 9
    },
    {
      "kind": "relationship",
      "ordinal": 50,
      "relationshipKind": "succession",
      "source": 9
    },
    {
      "kind": "relationship",
      "ordinal": 7,
      "relationshipKind": "flow",
      "source": 10
    },
    {
      "kind": "relationship",
      "ordinal": 14,
      "relationshipKind": "flow",
      "source": 10
    },
    {
      "kind": "relationship",
      "ordinal": 28,
      "relationshipKind": "flow",
      "source": 10
    },
    {
      "kind": "relationship",
      "ordinal": 42,
      "relationshipKind": "flow",
      "source": 10
    },
    {
      "kind": "relationship",
      "ordinal": 56,
      "relationshipKind": "typing",
      "source": 10
    },
    {
      "kind": "relationship",
      "ordinal": 90,
      "relationshipKind": "typing",
      "source": 10
    },
    {
      "kind": "relationship",
      "ordinal": 124,
      "relationshipKind": "typing",
      "source": 10
    },
    {
      "kind": "relationship",
      "ordinal": 62,
      "relationshipKind": "typing",
      "source": 12
    },
    {
      "kind": "relationship",
      "ordinal": 96,
      "relationshipKind": "typing",
      "source": 12
    },
    {
      "kind": "relationship",
      "ordinal": 130,
      "relationshipKind": "typing",
      "source": 12
    },
    {
      "kind": "relationship",
      "ordinal": 1,
      "relationshipKind": "flow",
      "source": 13
    },
    {
      "kind": "relationship",
      "ordinal": 64,
      "relationshipKind": "typing",
      "source": 13
    },
    {
      "kind": "relationship",
      "ordinal": 98,
      "relationshipKind": "typing",
      "source": 13
    },
    {
      "kind": "relationship",
      "ordinal": 132,
      "relationshipKind": "typing",
      "source": 13
    }
  ],
  "selectedView": {
    "reference": 15,
    "kind": "action-flow-view",
    "name": "overview",
    "source": 24
  },
  "completeness": {
    "status": "complete",
    "reasons": []
  },
  "projection": {
    "edges": [
      {
        "kind": "containment",
        "navigation": 18,
        "origin": 1,
        "provenance": "authored",
        "reference": 31,
        "source": 0,
        "target": 1
      },
      {
        "kind": "flow",
        "navigation": 19,
        "origin": 1,
        "provenance": "implied",
        "reference": 102,
        "source": 21,
        "target": 31
      },
      {
        "kind": "containment",
        "navigation": 19,
        "origin": 2,
        "provenance": "authored",
        "reference": 36,
        "source": 1,
        "target": 2
      },
      {
        "kind": "containment",
        "navigation": 19,
        "origin": 3,
        "provenance": "authored",
        "reference": 44,
        "source": 2,
        "target": 3
      },
      {
        "kind": "containment",
        "navigation": 20,
        "origin": 4,
        "provenance": "authored",
        "reference": 37,
        "source": 1,
        "target": 4
      },
      {
        "kind": "containment",
        "navigation": 20,
        "origin": 5,
        "provenance": "authored",
        "reference": 45,
        "source": 4,
        "target": 5
      },
      {
        "kind": "containment",
        "navigation": 21,
        "origin": 6,
        "provenance": "authored",
        "reference": 32,
        "source": 0,
        "target": 6
      },
      {
        "kind": "flow",
        "navigation": 22,
        "origin": 6,
        "provenance": "implied",
        "reference": 92,
        "source": 18,
        "target": 42
      },
      {
        "kind": "containment",
        "navigation": 22,
        "origin": 7,
        "provenance": "authored",
        "reference": 38,
        "source": 6,
        "target": 7
      },
      {
        "kind": "containment",
        "navigation": 22,
        "origin": 8,
        "provenance": "authored",
        "reference": 46,
        "source": 7,
        "target": 8
      },
      {
        "kind": "containment",
        "navigation": 23,
        "origin": 9,
        "provenance": "authored",
        "reference": 39,
        "source": 6,
        "target": 9
      },
      {
        "kind": "containment",
        "navigation": 23,
        "origin": 10,
        "provenance": "authored",
        "reference": 47,
        "source": 9,
        "target": 10
      },
      {
        "kind": "containment",
        "navigation": 12,
        "origin": 11,
        "provenance": "authored",
        "reference": 33,
        "source": 0,
        "target": 11
      },
      {
        "kind": "containment",
        "navigation": 8,
        "origin": 12,
        "provenance": "implied",
        "reference": 48,
        "source": 11,
        "target": 12
      },
      {
        "kind": "flow",
        "navigation": 9,
        "origin": 12,
        "provenance": "implied",
        "reference": 93,
        "source": 18,
        "target": 21
      },
      {
        "kind": "containment",
        "navigation": 9,
        "origin": 13,
        "provenance": "authored",
        "reference": 68,
        "source": 12,
        "target": 13
      },
      {
        "kind": "containment",
        "navigation": 9,
        "origin": 14,
        "provenance": "authored",
        "reference": 80,
        "source": 13,
        "target": 14
      },
      {
        "kind": "containment",
        "navigation": 10,
        "origin": 15,
        "provenance": "authored",
        "reference": 69,
        "source": 12,
        "target": 15
      },
      {
        "kind": "containment",
        "navigation": 10,
        "origin": 16,
        "provenance": "authored",
        "reference": 81,
        "source": 15,
        "target": 16
      },
      {
        "kind": "containment",
        "navigation": 4,
        "origin": 17,
        "provenance": "implied",
        "reference": 49,
        "source": 11,
        "target": 17
      },
      {
        "kind": "containment",
        "navigation": 5,
        "origin": 18,
        "provenance": "authored",
        "reference": 86,
        "source": 17,
        "target": 18
      },
      {
        "kind": "containment",
        "navigation": 7,
        "origin": 19,
        "provenance": "implied",
        "reference": 50,
        "source": 11,
        "target": 19
      },
      {
        "kind": "succession",
        "navigation": 7,
        "origin": 19,
        "provenance": "authored",
        "reference": 89,
        "source": 17,
        "target": 19
      },
      {
        "kind": "containment",
        "navigation": 0,
        "origin": 20,
        "provenance": "implied",
        "reference": 51,
        "source": 11,
        "target": 20
      },
      {
        "kind": "containment",
        "navigation": 2,
        "origin": 21,
        "provenance": "implied",
        "reference": 52,
        "source": 11,
        "target": 21
      },
      {
        "kind": "containment",
        "navigation": 14,
        "origin": 22,
        "provenance": "authored",
        "reference": 34,
        "source": 0,
        "target": 22
      },
      {
        "kind": "succession",
        "navigation": 14,
        "origin": 22,
        "provenance": "authored",
        "reference": 53,
        "source": 11,
        "target": 22
      },
      {
        "kind": "containment",
        "navigation": 8,
        "origin": 23,
        "provenance": "implied",
        "reference": 55,
        "source": 22,
        "target": 23
      },
      {
        "kind": "flow",
        "navigation": 9,
        "origin": 23,
        "provenance": "implied",
        "reference": 94,
        "source": 29,
        "target": 32
      },
      {
        "kind": "containment",
        "navigation": 9,
        "origin": 24,
        "provenance": "authored",
        "reference": 70,
        "source": 23,
        "target": 24
      },
      {
        "kind": "containment",
        "navigation": 9,
        "origin": 25,
        "provenance": "authored",
        "reference": 82,
        "source": 24,
        "target": 25
      },
      {
        "kind": "containment",
        "navigation": 10,
        "origin": 26,
        "provenance": "authored",
        "reference": 71,
        "source": 23,
        "target": 26
      },
      {
        "kind": "containment",
        "navigation": 10,
        "origin": 27,
        "provenance": "authored",
        "reference": 83,
        "source": 26,
        "target": 27
      },
      {
        "kind": "containment",
        "navigation": 4,
        "origin": 28,
        "provenance": "implied",
        "reference": 56,
        "source": 22,
        "target": 28
      },
      {
        "kind": "containment",
        "navigation": 5,
        "origin": 29,
        "provenance": "authored",
        "reference": 87,
        "source": 28,
        "target": 29
      },
      {
        "kind": "containment",
        "navigation": 7,
        "origin": 30,
        "provenance": "implied",
        "reference": 57,
        "source": 22,
        "target": 30
      },
      {
        "kind": "succession",
        "navigation": 7,
        "origin": 30,
        "provenance": "authored",
        "reference": 90,
        "source": 28,
        "target": 30
      },
      {
        "kind": "containment",
        "navigation": 0,
        "origin": 31,
        "provenance": "implied",
        "reference": 58,
        "source": 22,
        "target": 31
      },
      {
        "kind": "containment",
        "navigation": 2,
        "origin": 32,
        "provenance": "implied",
        "reference": 59,
        "source": 22,
        "target": 32
      },
      {
        "kind": "containment",
        "navigation": 16,
        "origin": 33,
        "provenance": "authored",
        "reference": 35,
        "source": 0,
        "target": 33
      },
      {
        "kind": "succession",
        "navigation": 16,
        "origin": 33,
        "provenance": "authored",
        "reference": 60,
        "source": 22,
        "target": 33
      },
      {
        "kind": "containment",
        "navigation": 8,
        "origin": 34,
        "provenance": "implied",
        "reference": 62,
        "source": 33,
        "target": 34
      },
      {
        "kind": "flow",
        "navigation": 9,
        "origin": 34,
        "provenance": "implied",
        "reference": 95,
        "source": 40,
        "target": 43
      },
      {
        "kind": "containment",
        "navigation": 9,
        "origin": 35,
        "provenance": "authored",
        "reference": 72,
        "source": 34,
        "target": 35
      },
      {
        "kind": "containment",
        "navigation": 9,
        "origin": 36,
        "provenance": "authored",
        "reference": 84,
        "source": 35,
        "target": 36
      },
      {
        "kind": "containment",
        "navigation": 10,
        "origin": 37,
        "provenance": "authored",
        "reference": 73,
        "source": 34,
        "target": 37
      },
      {
        "kind": "containment",
        "navigation": 10,
        "origin": 38,
        "provenance": "authored",
        "reference": 85,
        "source": 37,
        "target": 38
      },
      {
        "kind": "containment",
        "navigation": 4,
        "origin": 39,
        "provenance": "implied",
        "reference": 63,
        "source": 33,
        "target": 39
      },
      {
        "kind": "containment",
        "navigation": 5,
        "origin": 40,
        "provenance": "authored",
        "reference": 88,
        "source": 39,
        "target": 40
      },
      {
        "kind": "containment",
        "navigation": 7,
        "origin": 41,
        "provenance": "implied",
        "reference": 64,
        "source": 33,
        "target": 41
      },
      {
        "kind": "succession",
        "navigation": 7,
        "origin": 41,
        "provenance": "authored",
        "reference": 91,
        "source": 39,
        "target": 41
      },
      {
        "kind": "containment",
        "navigation": 0,
        "origin": 42,
        "provenance": "implied",
        "reference": 65,
        "source": 33,
        "target": 42
      },
      {
        "kind": "containment",
        "navigation": 2,
        "origin": 43,
        "provenance": "implied",
        "reference": 66,
        "source": 33,
        "target": 43
      }
    ],
    "exposedRoots": [
      0
    ],
    "kind": "action-flow-view",
    "metadata": {
      "actions": [
        0,
        11,
        17,
        19,
        22,
        28,
        30,
        33,
        39,
        41
      ],
      "controlNodes": []
    },
    "nodes": [
      {
        "compartments": [
          {
            "kind": "actions",
            "members": [
              11,
              22,
              33
            ],
            "provenance": "direct"
          },
          {
            "kind": "connections",
            "members": [
              1,
              6
            ],
            "provenance": "direct"
          }
        ],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "ActionDefinition",
        "multiplicity": null,
        "name": "Chain",
        "notationRole": "definition",
        "owner": null,
        "presentationKey": "p:cf388b95490d0d4d35bc289865f7ac4b3f52e9b7a9f4f32789b4cbb2f20f0940",
        "reference": 0,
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
        "metaclass": "FlowUsage",
        "multiplicity": null,
        "name": null,
        "notationRole": "usage",
        "owner": 0,
        "presentationKey": "p:30318b339a1f5024d4b5fa309854d4aad8242b39c2c63deb72f4228621abe3e1",
        "reference": 16,
        "source": 18,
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
        "metaclass": "FlowEnd",
        "multiplicity": null,
        "name": null,
        "notationRole": "unsupported",
        "owner": 1,
        "presentationKey": "p:b2258f1e988179ea0be35b271a43cebe107be8bbaf1a0a76a27821778aedae13",
        "reference": 18,
        "source": 19,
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
        "metaclass": "Feature",
        "multiplicity": null,
        "name": null,
        "notationRole": "unsupported",
        "owner": 2,
        "presentationKey": "p:ac0de77ceb982344cfde1482505e0ef5c7b26c27784bb23075a51562e51c3327",
        "reference": 22,
        "source": 19,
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
        "metaclass": "FlowEnd",
        "multiplicity": null,
        "name": null,
        "notationRole": "unsupported",
        "owner": 1,
        "presentationKey": "p:620972ba60beea2707c0e8efe1a6de643dc47e28134a6f5eeea6e6df2a489eb6",
        "reference": 19,
        "source": 20,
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
        "metaclass": "Feature",
        "multiplicity": null,
        "name": null,
        "notationRole": "unsupported",
        "owner": 4,
        "presentationKey": "p:bec1835eedbad3cd2edd089299bf1706173cbcc581b8a4bb624ef45d26be495a",
        "reference": 23,
        "source": 20,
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
        "metaclass": "FlowUsage",
        "multiplicity": null,
        "name": null,
        "notationRole": "usage",
        "owner": 0,
        "presentationKey": "p:13befc1b81963213a2b6d4c3ac7588d3fa1d7f146ff64918323c5b93bdee218c",
        "reference": 17,
        "source": 21,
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
        "metaclass": "FlowEnd",
        "multiplicity": null,
        "name": null,
        "notationRole": "unsupported",
        "owner": 6,
        "presentationKey": "p:c2cebbc542020f7b4da1100c0f974f50b212dc0d2e3fb68800c1cc8ec5493210",
        "reference": 20,
        "source": 22,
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
        "metaclass": "Feature",
        "multiplicity": null,
        "name": null,
        "notationRole": "unsupported",
        "owner": 7,
        "presentationKey": "p:ffaf56a0784cce8a3be73172d2970c7b477ded4164e91efc43170eed9fef9d9a",
        "reference": 24,
        "source": 22,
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
        "metaclass": "FlowEnd",
        "multiplicity": null,
        "name": null,
        "notationRole": "unsupported",
        "owner": 6,
        "presentationKey": "p:5ec9bd6166fe50d8c5d8371e4fd9369f0c512fa7f7599bacaff6830b940de677",
        "reference": 21,
        "source": 23,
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
        "metaclass": "Feature",
        "multiplicity": null,
        "name": null,
        "notationRole": "unsupported",
        "owner": 9,
        "presentationKey": "p:614311c8ce092400d2d6a0219349e333bf7af4901be465c6120a283eeba50d0f",
        "reference": 25,
        "source": 23,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "absent"
        }
      },
      {
        "compartments": [
          {
            "kind": "attributes",
            "members": [
              20,
              21
            ],
            "provenance": "inherited"
          },
          {
            "kind": "actions",
            "members": [
              17,
              19
            ],
            "provenance": "inherited"
          },
          {
            "kind": "connections",
            "members": [
              12
            ],
            "provenance": "inherited"
          }
        ],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "ActionUsage",
        "multiplicity": null,
        "name": "s1",
        "notationRole": "usage",
        "owner": 0,
        "presentationKey": "p:515fa277d34d626ac2727393363b8d3fcbd731342d7509294810e3de05e7daaf",
        "reference": 3,
        "source": 12,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "resolved",
          "types": [
            {
              "label": "Inner",
              "reference": 6
            }
          ]
        }
      },
      {
        "compartments": [],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "FlowUsage",
        "multiplicity": null,
        "name": null,
        "notationRole": "usage",
        "owner": 11,
        "presentationKey": "p:83c8324c774ed146350ba469bb3ab638438278b504e2ef72abc1366f20e41c0a",
        "reference": 26,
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
        "metaclass": "FlowEnd",
        "multiplicity": null,
        "name": null,
        "notationRole": "unsupported",
        "owner": 12,
        "presentationKey": "p:17e92886002a288d4ad7bf57a972d998d337abf0313104dd4fec2eabc81679ba",
        "reference": 27,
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
        "metaclass": "Feature",
        "multiplicity": null,
        "name": null,
        "notationRole": "unsupported",
        "owner": 13,
        "presentationKey": "p:ec104612314fac1f9bb810fad77f1745c5b59f11f1c6c13ab9655abcd04b477d",
        "reference": 29,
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
        "metaclass": "FlowEnd",
        "multiplicity": null,
        "name": null,
        "notationRole": "unsupported",
        "owner": 12,
        "presentationKey": "p:52deeb10e15582fb7035663db94a79af1be442a94107a6311b604bc9dcc3859f",
        "reference": 28,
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
        "featureDirection": null,
        "metaclass": "Feature",
        "multiplicity": null,
        "name": null,
        "notationRole": "unsupported",
        "owner": 15,
        "presentationKey": "p:4730367af84bfddecaaa996060b6dc1cabbc36f70f0cd43eaea54ab1ab3accb3",
        "reference": 30,
        "source": 10,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "absent"
        }
      },
      {
        "compartments": [
          {
            "kind": "attributes",
            "members": [
              18
            ],
            "provenance": "direct"
          }
        ],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "ActionUsage",
        "multiplicity": null,
        "name": "a1",
        "notationRole": "usage",
        "owner": 11,
        "presentationKey": "p:f5ac2e05951dd1c60f93894a7b901a0054aa97ffb9c5966a7d9bbf73f6ddd9a8",
        "reference": 9,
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
        "direction": "out",
        "featureDirection": "out",
        "metaclass": "ReferenceUsage",
        "multiplicity": null,
        "name": "made",
        "notationRole": "reference-usage",
        "owner": 17,
        "presentationKey": "p:77455e6d8c55446bcb8716585c2e71a7357c19db8335a4cf75e3ad91555ee155",
        "reference": 10,
        "source": 5,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "resolved",
          "types": [
            {
              "label": "Signal",
              "reference": 14
            }
          ]
        }
      },
      {
        "compartments": [],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "ActionUsage",
        "multiplicity": null,
        "name": "a2",
        "notationRole": "usage",
        "owner": 11,
        "presentationKey": "p:c553a47f1470e4ed0b67a9d1677651c13fd21b551fe379cb488edd37fe6c8c71",
        "reference": 11,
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
        "direction": "in",
        "featureDirection": "in",
        "metaclass": "ReferenceUsage",
        "multiplicity": null,
        "name": "input",
        "notationRole": "reference-usage",
        "owner": 11,
        "presentationKey": "p:0bb99a9833bef523124e4e917695535b9e55e4947fd30ad99a23fcfa230da56c",
        "reference": 12,
        "source": 0,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "resolved",
          "types": [
            {
              "label": "Signal",
              "reference": 14
            }
          ]
        }
      },
      {
        "compartments": [],
        "conjugated": false,
        "direction": "out",
        "featureDirection": "out",
        "metaclass": "ReferenceUsage",
        "multiplicity": null,
        "name": "output",
        "notationRole": "reference-usage",
        "owner": 11,
        "presentationKey": "p:79b525985074273abc02aa0065d70a89caaee70c56371f18ac63020bf1bdd425",
        "reference": 13,
        "source": 2,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "resolved",
          "types": [
            {
              "label": "Signal",
              "reference": 14
            }
          ]
        }
      },
      {
        "compartments": [
          {
            "kind": "attributes",
            "members": [
              31,
              32
            ],
            "provenance": "inherited"
          },
          {
            "kind": "actions",
            "members": [
              28,
              30
            ],
            "provenance": "inherited"
          },
          {
            "kind": "connections",
            "members": [
              23
            ],
            "provenance": "inherited"
          }
        ],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "ActionUsage",
        "multiplicity": null,
        "name": "s2",
        "notationRole": "usage",
        "owner": 0,
        "presentationKey": "p:6b4f662287d4c7eb505af65095765e5cdac4f24d83e85ff66fc78e3f73201be7",
        "reference": 4,
        "source": 14,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "resolved",
          "types": [
            {
              "label": "Inner",
              "reference": 6
            }
          ]
        }
      },
      {
        "compartments": [],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "FlowUsage",
        "multiplicity": null,
        "name": null,
        "notationRole": "usage",
        "owner": 22,
        "presentationKey": "p:3b5f66655daeb92a6ccc30a2ae709c44c21255911d458ba2ea765a00877a98bb",
        "reference": 26,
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
        "metaclass": "FlowEnd",
        "multiplicity": null,
        "name": null,
        "notationRole": "unsupported",
        "owner": 23,
        "presentationKey": "p:6f859fe748016264588cff60a56f499bd946498664af9b2b8bcbad373869acb3",
        "reference": 27,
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
        "metaclass": "Feature",
        "multiplicity": null,
        "name": null,
        "notationRole": "unsupported",
        "owner": 24,
        "presentationKey": "p:d344c1e17b3d04eaf7aa667a7af5923cf7c88e8d8a093300e089419d91e561c7",
        "reference": 29,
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
        "metaclass": "FlowEnd",
        "multiplicity": null,
        "name": null,
        "notationRole": "unsupported",
        "owner": 23,
        "presentationKey": "p:abddd069ef97a6ccfad824ac007f3db7e71f11715e07cf364d69fd1ebd42d471",
        "reference": 28,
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
        "featureDirection": null,
        "metaclass": "Feature",
        "multiplicity": null,
        "name": null,
        "notationRole": "unsupported",
        "owner": 26,
        "presentationKey": "p:7e4746d7a104bf6005be0d5b5e13344916d50640c3f4dc17ae5f48807f6d3005",
        "reference": 30,
        "source": 10,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "absent"
        }
      },
      {
        "compartments": [
          {
            "kind": "attributes",
            "members": [
              29
            ],
            "provenance": "direct"
          }
        ],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "ActionUsage",
        "multiplicity": null,
        "name": "a1",
        "notationRole": "usage",
        "owner": 22,
        "presentationKey": "p:653b8e4e2b00bb2b3f4db3dd3a4aed98bbf09c79f48a15396c3896e548298831",
        "reference": 9,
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
        "direction": "out",
        "featureDirection": "out",
        "metaclass": "ReferenceUsage",
        "multiplicity": null,
        "name": "made",
        "notationRole": "reference-usage",
        "owner": 28,
        "presentationKey": "p:ccbfac6412f638da7e72e7a72c00b53e00b4954c44b681fe360237d8a492dcff",
        "reference": 10,
        "source": 5,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "resolved",
          "types": [
            {
              "label": "Signal",
              "reference": 14
            }
          ]
        }
      },
      {
        "compartments": [],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "ActionUsage",
        "multiplicity": null,
        "name": "a2",
        "notationRole": "usage",
        "owner": 22,
        "presentationKey": "p:e12f928832b7761f4df325811eb01f32c0e5209de8649ed67d38828e65694d59",
        "reference": 11,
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
        "direction": "in",
        "featureDirection": "in",
        "metaclass": "ReferenceUsage",
        "multiplicity": null,
        "name": "input",
        "notationRole": "reference-usage",
        "owner": 22,
        "presentationKey": "p:8c51df378a58bd8f797f8d22ec870c173980eb98b57c8688082ab19f8a7af923",
        "reference": 12,
        "source": 0,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "resolved",
          "types": [
            {
              "label": "Signal",
              "reference": 14
            }
          ]
        }
      },
      {
        "compartments": [],
        "conjugated": false,
        "direction": "out",
        "featureDirection": "out",
        "metaclass": "ReferenceUsage",
        "multiplicity": null,
        "name": "output",
        "notationRole": "reference-usage",
        "owner": 22,
        "presentationKey": "p:4a9d3d3b839ae6c4d55b8196bd1431abde5f835933270d4041554866ff38b3f4",
        "reference": 13,
        "source": 2,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "resolved",
          "types": [
            {
              "label": "Signal",
              "reference": 14
            }
          ]
        }
      },
      {
        "compartments": [
          {
            "kind": "attributes",
            "members": [
              42,
              43
            ],
            "provenance": "inherited"
          },
          {
            "kind": "actions",
            "members": [
              39,
              41
            ],
            "provenance": "inherited"
          },
          {
            "kind": "connections",
            "members": [
              34
            ],
            "provenance": "inherited"
          }
        ],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "ActionUsage",
        "multiplicity": null,
        "name": "s3",
        "notationRole": "usage",
        "owner": 0,
        "presentationKey": "p:8d3e0abac92da899d920d0dcb4d3533d709c751171ef5ba3692abd46812e5f85",
        "reference": 5,
        "source": 16,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "resolved",
          "types": [
            {
              "label": "Inner",
              "reference": 6
            }
          ]
        }
      },
      {
        "compartments": [],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "FlowUsage",
        "multiplicity": null,
        "name": null,
        "notationRole": "usage",
        "owner": 33,
        "presentationKey": "p:c1a368d170ba149054ca77c897e3f2f20cc20bf4839baba20123fbe6f12cc0a4",
        "reference": 26,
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
        "metaclass": "FlowEnd",
        "multiplicity": null,
        "name": null,
        "notationRole": "unsupported",
        "owner": 34,
        "presentationKey": "p:098c7ed38b547f99601058aa5e3d486b16d522431d22f761a8998e5375e846aa",
        "reference": 27,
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
        "metaclass": "Feature",
        "multiplicity": null,
        "name": null,
        "notationRole": "unsupported",
        "owner": 35,
        "presentationKey": "p:8d84192a46b77b4ec926d7fd0a7cc566e1f8612ffcb6290140d4ff410a106ca1",
        "reference": 29,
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
        "metaclass": "FlowEnd",
        "multiplicity": null,
        "name": null,
        "notationRole": "unsupported",
        "owner": 34,
        "presentationKey": "p:f80d50002207972b9c74a5ef256492fb779e2d32e495e724eb0694a21bb64095",
        "reference": 28,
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
        "featureDirection": null,
        "metaclass": "Feature",
        "multiplicity": null,
        "name": null,
        "notationRole": "unsupported",
        "owner": 37,
        "presentationKey": "p:fac378f184f5fcf16c8c4477564d357248998fd209cafb6dc6abb589b377bc94",
        "reference": 30,
        "source": 10,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "absent"
        }
      },
      {
        "compartments": [
          {
            "kind": "attributes",
            "members": [
              40
            ],
            "provenance": "direct"
          }
        ],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "ActionUsage",
        "multiplicity": null,
        "name": "a1",
        "notationRole": "usage",
        "owner": 33,
        "presentationKey": "p:98fc2efa5944c47be457e161d926de3f3b65c652996ed87bdb93c9c03292366e",
        "reference": 9,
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
        "direction": "out",
        "featureDirection": "out",
        "metaclass": "ReferenceUsage",
        "multiplicity": null,
        "name": "made",
        "notationRole": "reference-usage",
        "owner": 39,
        "presentationKey": "p:40831f6ffa669e9e2550a09b5eb20d00d62e543144759689f43afae46b77570b",
        "reference": 10,
        "source": 5,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "resolved",
          "types": [
            {
              "label": "Signal",
              "reference": 14
            }
          ]
        }
      },
      {
        "compartments": [],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "ActionUsage",
        "multiplicity": null,
        "name": "a2",
        "notationRole": "usage",
        "owner": 33,
        "presentationKey": "p:13bd791e6a3b9ea4940e31967aa34b70a9539d721e0909f4b009771bc63ef8ea",
        "reference": 11,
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
        "direction": "in",
        "featureDirection": "in",
        "metaclass": "ReferenceUsage",
        "multiplicity": null,
        "name": "input",
        "notationRole": "reference-usage",
        "owner": 33,
        "presentationKey": "p:33d7e3c711b82800dae8496dc6d0335b22e37b2b946ad42f67d942be3dc2a622",
        "reference": 12,
        "source": 0,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "resolved",
          "types": [
            {
              "label": "Signal",
              "reference": 14
            }
          ]
        }
      },
      {
        "compartments": [],
        "conjugated": false,
        "direction": "out",
        "featureDirection": "out",
        "metaclass": "ReferenceUsage",
        "multiplicity": null,
        "name": "output",
        "notationRole": "reference-usage",
        "owner": 33,
        "presentationKey": "p:c17fddb01249aa031e9597a16a1365004ac091cd6c83ea189230962dd370399b",
        "reference": 13,
        "source": 2,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "resolved",
          "types": [
            {
              "label": "Signal",
              "reference": 14
            }
          ]
        }
      }
    ],
    "relationships": [
      {
        "kind": "flowSource",
        "navigation": 19,
        "provenance": "authored",
        "reference": 40,
        "source": 1,
        "target": {
          "node": 21,
          "status": "resolved"
        }
      },
      {
        "kind": "flowTarget",
        "navigation": 20,
        "provenance": "authored",
        "reference": 42,
        "source": 1,
        "target": {
          "node": 31,
          "status": "resolved"
        }
      },
      {
        "kind": "flowSource",
        "navigation": 22,
        "provenance": "authored",
        "reference": 41,
        "source": 6,
        "target": {
          "node": 18,
          "status": "resolved"
        }
      },
      {
        "kind": "flowTarget",
        "navigation": 23,
        "provenance": "authored",
        "reference": 43,
        "source": 6,
        "target": {
          "node": 42,
          "status": "resolved"
        }
      },
      {
        "kind": "typing",
        "navigation": 13,
        "provenance": "authored",
        "reference": 54,
        "source": 11,
        "target": {
          "reference": 6,
          "status": "resolved"
        }
      },
      {
        "kind": "flowSource",
        "navigation": 9,
        "provenance": "authored",
        "reference": 74,
        "source": 12,
        "target": {
          "node": 18,
          "status": "resolved"
        }
      },
      {
        "kind": "flowTarget",
        "navigation": 10,
        "provenance": "authored",
        "reference": 77,
        "source": 12,
        "target": {
          "node": 21,
          "status": "resolved"
        }
      },
      {
        "kind": "typing",
        "navigation": 6,
        "provenance": "authored",
        "reference": 96,
        "source": 18,
        "target": {
          "reference": 14,
          "status": "resolved"
        }
      },
      {
        "kind": "typing",
        "navigation": 1,
        "provenance": "authored",
        "reference": 99,
        "source": 20,
        "target": {
          "reference": 14,
          "status": "resolved"
        }
      },
      {
        "kind": "typing",
        "navigation": 3,
        "provenance": "authored",
        "reference": 103,
        "source": 21,
        "target": {
          "reference": 14,
          "status": "resolved"
        }
      },
      {
        "kind": "typing",
        "navigation": 15,
        "provenance": "authored",
        "reference": 61,
        "source": 22,
        "target": {
          "reference": 6,
          "status": "resolved"
        }
      },
      {
        "kind": "flowSource",
        "navigation": 9,
        "provenance": "authored",
        "reference": 75,
        "source": 23,
        "target": {
          "node": 29,
          "status": "resolved"
        }
      },
      {
        "kind": "flowTarget",
        "navigation": 10,
        "provenance": "authored",
        "reference": 78,
        "source": 23,
        "target": {
          "node": 32,
          "status": "resolved"
        }
      },
      {
        "kind": "typing",
        "navigation": 6,
        "provenance": "authored",
        "reference": 97,
        "source": 29,
        "target": {
          "reference": 14,
          "status": "resolved"
        }
      },
      {
        "kind": "typing",
        "navigation": 1,
        "provenance": "authored",
        "reference": 100,
        "source": 31,
        "target": {
          "reference": 14,
          "status": "resolved"
        }
      },
      {
        "kind": "typing",
        "navigation": 3,
        "provenance": "authored",
        "reference": 104,
        "source": 32,
        "target": {
          "reference": 14,
          "status": "resolved"
        }
      },
      {
        "kind": "typing",
        "navigation": 17,
        "provenance": "authored",
        "reference": 67,
        "source": 33,
        "target": {
          "reference": 6,
          "status": "resolved"
        }
      },
      {
        "kind": "flowSource",
        "navigation": 9,
        "provenance": "authored",
        "reference": 76,
        "source": 34,
        "target": {
          "node": 40,
          "status": "resolved"
        }
      },
      {
        "kind": "flowTarget",
        "navigation": 10,
        "provenance": "authored",
        "reference": 79,
        "source": 34,
        "target": {
          "node": 43,
          "status": "resolved"
        }
      },
      {
        "kind": "typing",
        "navigation": 6,
        "provenance": "authored",
        "reference": 98,
        "source": 40,
        "target": {
          "reference": 14,
          "status": "resolved"
        }
      },
      {
        "kind": "typing",
        "navigation": 1,
        "provenance": "authored",
        "reference": 101,
        "source": 42,
        "target": {
          "reference": 14,
          "status": "resolved"
        }
      },
      {
        "kind": "typing",
        "navigation": 3,
        "provenance": "authored",
        "reference": 105,
        "source": 43,
        "target": {
          "reference": 14,
          "status": "resolved"
        }
      }
    ],
    "scene": {
      "kind": "action-flow"
    }
  }
}

~~~
