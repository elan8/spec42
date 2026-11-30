# META
~~~ini
description=Unexposed include targets and filtered actor parameters have no nodes or edges in a General View
type=generate
libraries=standard
plugin=native:diagram
viewKind=general-view
viewDocument=tests/fixtures/use_case_general_view.sysml
viewQualifiedName=TicketMachineCases::purchaseOnly
repositorySources=tests/fixtures/use_case_general_view.sysml
require_complete_publication=true
require_no_diagnostics=true
~~~
# DIAGNOSTICS
~~~sexpr
(fixture-diagnostics
  (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml"
    (diagnostics
    )
  )
)
~~~
# SMG
~~~sexpr
(semantic-model
  (publication (phase resolved) (completeness complete) (has-evaluation true) (source-digest "blake3:5eaae91bed42d9332a6a2d018ad47fd09f550e29849bc4d49eb3983c9ff1a42d") (admitted (standard-library 94)))
  (declarations
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases"))) (kind package) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (anonymous (kind import) (ordinal 0))))) (kind import) (membership (kind import) (visibility private)) (authored (membership (kind import) (visibility private)) (relationships (membershipImport (reference "StandardViewDefinitions::GeneralView") (import (shape membership) (recursive false))))))
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::MachineService"))) (kind use-case-def) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::Passenger"))) (kind part-def) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::PaymentService"))) (kind part-def) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::TicketMachine"))) (kind part-def) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::authorizePayment"))) (kind use-case) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "MachineService")))))
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket"))) (kind use-case) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "MachineService")) (includeUseCase (reference "authorizePayment")))))
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::issueTicket"))) (kind use-case) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "MachineService")))))
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::machine"))) (kind subject) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "TicketMachine")))))
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::passenger"))) (kind case-actor) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "Passenger")))))
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::paymentService"))) (kind case-actor) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "PaymentService")))))
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::purchaseOnly"))) (kind view) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "GeneralView")) (filterMetadataTest (reference "SysML::PartUsage")))))
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "purchaseOnly")) (anonymous (kind expose) (ordinal 0))))) (kind expose) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (viewExpose (reference "buyTicket")))))
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::ticketServices"))) (kind view) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "GeneralView")))))
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "ticketServices")) (anonymous (kind expose) (ordinal 0))))) (kind expose) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (viewExpose (reference "buyTicket")))))
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "ticketServices")) (anonymous (kind expose) (ordinal 1))))) (kind expose) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (viewExpose (reference "authorizePayment")))))
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "ticketServices")) (anonymous (kind expose) (ordinal 2))))) (kind expose) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (viewExpose (reference "MachineService")))))
  )
  (references
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (anonymous (kind import) (ordinal 0))))) (kind membershipImport) (ordinal 0))
      (authored-target "StandardViewDefinitions::GeneralView")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GeneralView")))))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::authorizePayment"))) (kind featureTyping) (ordinal 0))
      (authored-target "MachineService")
      (outcome (status resolved) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::MachineService")))))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket"))) (kind featureTyping) (ordinal 0))
      (authored-target "MachineService")
      (outcome (status resolved) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::MachineService")))))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket"))) (kind includeUseCase) (ordinal 0))
      (authored-target "authorizePayment")
      (outcome (status resolved) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::authorizePayment")))))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::issueTicket"))) (kind featureTyping) (ordinal 0))
      (authored-target "MachineService")
      (outcome (status resolved) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::MachineService")))))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::machine"))) (kind featureTyping) (ordinal 0))
      (authored-target "TicketMachine")
      (outcome (status resolved) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::TicketMachine")))))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::passenger"))) (kind featureTyping) (ordinal 0))
      (authored-target "Passenger")
      (outcome (status resolved) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::Passenger")))))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::paymentService"))) (kind featureTyping) (ordinal 0))
      (authored-target "PaymentService")
      (outcome (status resolved) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::PaymentService")))))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::purchaseOnly"))) (kind featureTyping) (ordinal 0))
      (authored-target "GeneralView")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GeneralView")))))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::purchaseOnly"))) (kind filterMetadataTest) (ordinal 0))
      (authored-target "SysML::PartUsage")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/sys_ml.md") (qualified-name "SysML::Systems::PartUsage")))))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "purchaseOnly")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0))
      (authored-target "buyTicket")
      (outcome (status resolved) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket")))))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::ticketServices"))) (kind featureTyping) (ordinal 0))
      (authored-target "GeneralView")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GeneralView")))))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "ticketServices")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0))
      (authored-target "buyTicket")
      (outcome (status resolved) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket")))))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "ticketServices")) (anonymous (kind expose) (ordinal 1))))) (kind viewExpose) (ordinal 0))
      (authored-target "authorizePayment")
      (outcome (status resolved) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::authorizePayment")))))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "ticketServices")) (anonymous (kind expose) (ordinal 2))))) (kind viewExpose) (ordinal 0))
      (authored-target "MachineService")
      (outcome (status resolved) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::MachineService")))))
  )
  (relationships
    (relationship (kind typing) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::authorizePayment"))) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::MachineService"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::authorizePayment"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind typing) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket"))) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::MachineService"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind includeUseCase) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket"))) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::authorizePayment"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket"))) (kind includeUseCase) (ordinal 0)))
    (relationship (kind typing) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::issueTicket"))) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::MachineService"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::issueTicket"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind typing) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::machine"))) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::TicketMachine"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::machine"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind typing) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::passenger"))) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::Passenger"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::passenger"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind typing) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::paymentService"))) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::PaymentService"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::paymentService"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind typing) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::purchaseOnly"))) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GeneralView"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::purchaseOnly"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind filterMetadataTest) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::purchaseOnly"))) (target (node (document "memory://snapshot/sysml.library/sys_ml.md") (qualified-name "SysML::Systems::PartUsage"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::purchaseOnly"))) (kind filterMetadataTest) (ordinal 0)))
    (relationship (kind viewExpose) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "purchaseOnly")) (anonymous (kind expose) (ordinal 0))))) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "purchaseOnly")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0)))
    (relationship (kind typing) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::ticketServices"))) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GeneralView"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::ticketServices"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind viewExpose) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "ticketServices")) (anonymous (kind expose) (ordinal 0))))) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "ticketServices")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0)))
    (relationship (kind viewExpose) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "ticketServices")) (anonymous (kind expose) (ordinal 1))))) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::authorizePayment"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "ticketServices")) (anonymous (kind expose) (ordinal 1))))) (kind viewExpose) (ordinal 0)))
    (relationship (kind viewExpose) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "ticketServices")) (anonymous (kind expose) (ordinal 2))))) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::MachineService"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "ticketServices")) (anonymous (kind expose) (ordinal 2))))) (kind viewExpose) (ordinal 0)))
    (relationship (kind specialization) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::MachineService"))) (target (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase"))) (provenance implied))
    (relationship (kind specialization) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::Passenger"))) (target (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part"))) (provenance implied))
    (relationship (kind specialization) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::PaymentService"))) (target (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part"))) (provenance implied))
    (relationship (kind specialization) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::TicketMachine"))) (target (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::authorizePayment"))) (target (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::useCases"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket"))) (target (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::useCases"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::issueTicket"))) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::issueTicket"))) (target (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase::subUseCases"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::issueTicket"))) (target (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::useCases"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::machine"))) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket"))) (provenance implied))
    (relationship (kind redefinition) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::machine"))) (target (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase::subj"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::passenger"))) (target (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::Case::actors"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::passenger"))) (target (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::passenger"))) (target (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::passenger"))) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::paymentService"))) (target (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::Case::actors"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::paymentService"))) (target (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::paymentService"))) (target (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::paymentService"))) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::purchaseOnly"))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::views"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "purchaseOnly")) (anonymous (kind expose) (ordinal 0))))) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::purchaseOnly"))) (provenance implied))
    (relationship (kind subsetting) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::ticketServices"))) (target (node (document "memory://snapshot/sysml.library/views.md") (qualified-name "Views::views"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "ticketServices")) (anonymous (kind expose) (ordinal 0))))) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::ticketServices"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "ticketServices")) (anonymous (kind expose) (ordinal 1))))) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::ticketServices"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "ticketServices")) (anonymous (kind expose) (ordinal 2))))) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::ticketServices"))) (provenance implied))
  )
  (evaluation
    (filter (owner (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::purchaseOnly"))) (form view) (state unsupported) (start 26 15) (end 26 36))
  )
)
~~~
# TYPES
~~~sexpr
(types
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::MachineService")))
      (supertype (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/calculations.md") (qualified-name "Calculations::Calculation")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::Case")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Evaluation")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase")) (scopes any subclassification))
      (subtype (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::authorizePayment")) (scopes any))
      (subtype (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket")) (scopes any))
      (subtype (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::issueTicket")) (scopes any))
    )
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::Passenger")))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (scopes any subclassification))
      (subtype (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::passenger")) (scopes any))
    )
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::PaymentService")))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (scopes any subclassification))
      (subtype (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::paymentService")) (scopes any))
    )
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::TicketMachine")))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any subclassification))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (scopes any subclassification))
      (subtype (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::machine")) (scopes any))
    )
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::authorizePayment")))
      (type (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::MachineService")) (provenance authored))
      (effective-type (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (source inherited) (from (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions"))))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/calculations.md") (qualified-name "Calculations::Calculation")) (source inherited) (from (node (document "memory://snapshot/sysml.library/calculations.md") (qualified-name "Calculations::calculations"))))
      (effective-type (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::Case")) (source inherited) (from (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::cases"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Evaluation")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::evaluations"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::performances"))))
      (effective-type (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase")) (source inherited) (from (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::useCases"))))
      (effective-type (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::MachineService")) (source direct))
      (supertype (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/calculations.md") (qualified-name "Calculations::Calculation")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/calculations.md") (qualified-name "Calculations::calculations")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::Case")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::cases")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Evaluation")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::evaluations")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::performances")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::useCases")) (scopes any feature))
      (supertype (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::MachineService")) (scopes any))
    )
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket")))
      (type (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::MachineService")) (provenance authored))
      (effective-type (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (source inherited) (from (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions"))))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/calculations.md") (qualified-name "Calculations::Calculation")) (source inherited) (from (node (document "memory://snapshot/sysml.library/calculations.md") (qualified-name "Calculations::calculations"))))
      (effective-type (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::Case")) (source inherited) (from (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::cases"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Evaluation")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::evaluations"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::performances"))))
      (effective-type (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase")) (source inherited) (from (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::useCases"))))
      (effective-type (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::MachineService")) (source direct))
      (supertype (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/calculations.md") (qualified-name "Calculations::Calculation")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/calculations.md") (qualified-name "Calculations::calculations")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::Case")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::cases")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Evaluation")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::evaluations")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::performances")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::useCases")) (scopes any feature))
      (supertype (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::MachineService")) (scopes any))
    )
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::issueTicket")))
      (featured-by (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket")))
      (type (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::MachineService")) (provenance authored))
      (effective-type (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (source inherited) (from (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action::subactions"))))
      (effective-type (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (source inherited) (from (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions"))))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/calculations.md") (qualified-name "Calculations::Calculation")) (source inherited) (from (node (document "memory://snapshot/sysml.library/calculations.md") (qualified-name "Calculations::Calculation::subcalculations"))))
      (effective-type (node (document "memory://snapshot/sysml.library/calculations.md") (qualified-name "Calculations::Calculation")) (source inherited) (from (node (document "memory://snapshot/sysml.library/calculations.md") (qualified-name "Calculations::calculations"))))
      (effective-type (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::Case")) (source inherited) (from (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::Case::subcases"))))
      (effective-type (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::Case")) (source inherited) (from (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::cases"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::timeEnclosedOccurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Evaluation")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::evaluations"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance::enclosedPerformances"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance::subperformances"))))
      (effective-type (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (source inherited) (from (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::performances"))))
      (effective-type (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase")) (source inherited) (from (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase::subUseCases"))))
      (effective-type (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase")) (source inherited) (from (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::useCases"))))
      (effective-type (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::MachineService")) (source direct))
      (supertype (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::Action::subactions")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/actions.md") (qualified-name "Actions::actions")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/calculations.md") (qualified-name "Calculations::Calculation")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/calculations.md") (qualified-name "Calculations::Calculation::subcalculations")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/calculations.md") (qualified-name "Calculations::calculations")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::Case")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::Case::subcases")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::cases")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::timeEnclosedOccurrences")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Evaluation")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance::enclosedPerformances")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::Performance::subperformances")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::evaluations")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/performances.md") (qualified-name "Performances::performances")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase::subUseCases")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::useCases")) (scopes any feature))
      (supertype (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::MachineService")) (scopes any))
    )
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::machine")))
      (featured-by (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket")))
      (type (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::TicketMachine")) (provenance authored))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::Case::subj"))))
      (effective-type (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::TicketMachine")) (source direct))
      (supertype (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::Case::subj")) (scopes any feature))
      (supertype (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (scopes any))
      (supertype (node (document "memory://snapshot/sysml.library/use_cases.md") (qualified-name "UseCases::UseCase::subj")) (scopes any feature))
      (supertype (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::TicketMachine")) (scopes any))
    )
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::passenger")))
      (featured-by (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket")))
      (type (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::Passenger")) (provenance authored))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (source inherited) (from (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::items"))))
      (effective-type (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (source inherited) (from (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::objects"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (source inherited) (from (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::Case::actors"))))
      (effective-type (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (source inherited) (from (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts"))))
      (effective-type (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::Passenger")) (source direct))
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
      (supertype (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::Passenger")) (scopes any))
    )
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::paymentService")))
      (featured-by (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket")))
      (type (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::PaymentService")) (provenance authored))
      (effective-type (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::Anything")) (source inherited) (from (node (document "memory://snapshot/sysml.library/base.md") (qualified-name "Base::things"))))
      (effective-type (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::Item")) (source inherited) (from (node (document "memory://snapshot/sysml.library/items.md") (qualified-name "Items::items"))))
      (effective-type (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::Object")) (source inherited) (from (node (document "memory://snapshot/sysml.library/objects.md") (qualified-name "Objects::objects"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence::suboccurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::Occurrence")) (source inherited) (from (node (document "memory://snapshot/sysml.library/occurrences.md") (qualified-name "Occurrences::occurrences"))))
      (effective-type (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (source inherited) (from (node (document "memory://snapshot/sysml.library/cases.md") (qualified-name "Cases::Case::actors"))))
      (effective-type (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::Part")) (source inherited) (from (node (document "memory://snapshot/sysml.library/parts.md") (qualified-name "Parts::parts"))))
      (effective-type (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::PaymentService")) (source direct))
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
      (supertype (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::PaymentService")) (scopes any))
    )
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::purchaseOnly")))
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
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "purchaseOnly")) (anonymous (kind expose) (ordinal 0)))))
      (featured-by (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::purchaseOnly")))
    )
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::ticketServices")))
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
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "ticketServices")) (anonymous (kind expose) (ordinal 0)))))
      (featured-by (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::ticketServices")))
    )
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "ticketServices")) (anonymous (kind expose) (ordinal 1)))))
      (featured-by (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::ticketServices")))
    )
    (declaration (id (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "ticketServices")) (anonymous (kind expose) (ordinal 2)))))
      (featured-by (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::ticketServices")))
    )
)
~~~
# NAVIGATION
~~~sexpr
(navigation
  (query (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (range (start 1 19) (end 1 55)) (probe (position 1 19))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (anonymous (kind import) (ordinal 0))))) (kind membershipImport) (ordinal 0) (authored-target "StandardViewDefinitions::GeneralView")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GeneralView")))))
    )
  )
  (query (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (range (start 16 32) (end 16 46)) (probe (position 16 32))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::authorizePayment"))) (kind featureTyping) (ordinal 0) (authored-target "MachineService")
      (outcome (status resolved) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::MachineService")))))
    )
  )
  (query (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (range (start 8 25) (end 8 39)) (probe (position 8 25))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket"))) (kind featureTyping) (ordinal 0) (authored-target "MachineService")
      (outcome (status resolved) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::MachineService")))))
    )
  )
  (query (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (range (start 12 16) (end 12 32)) (probe (position 12 16))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket"))) (kind includeUseCase) (ordinal 0) (authored-target "authorizePayment")
      (outcome (status resolved) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::authorizePayment")))))
    )
  )
  (query (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (range (start 13 39) (end 13 53)) (probe (position 13 39))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::issueTicket"))) (kind featureTyping) (ordinal 0) (authored-target "MachineService")
      (outcome (status resolved) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::MachineService")))))
    )
  )
  (query (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (range (start 9 26) (end 9 39)) (probe (position 9 26))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::machine"))) (kind featureTyping) (ordinal 0) (authored-target "TicketMachine")
      (outcome (status resolved) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::TicketMachine")))))
    )
  )
  (query (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (range (start 10 26) (end 10 35)) (probe (position 10 26))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::passenger"))) (kind featureTyping) (ordinal 0) (authored-target "Passenger")
      (outcome (status resolved) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::Passenger")))))
    )
  )
  (query (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (range (start 11 31) (end 11 45)) (probe (position 11 31))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket::paymentService"))) (kind featureTyping) (ordinal 0) (authored-target "PaymentService")
      (outcome (status resolved) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::PaymentService")))))
    )
  )
  (query (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (range (start 24 24) (end 24 35)) (probe (position 24 24))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::purchaseOnly"))) (kind featureTyping) (ordinal 0) (authored-target "GeneralView")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GeneralView")))))
    )
  )
  (query (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (range (start 26 20) (end 26 36)) (probe (position 26 20))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::purchaseOnly"))) (kind filterMetadataTest) (ordinal 0) (authored-target "SysML::PartUsage")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/sys_ml.md") (qualified-name "SysML::Systems::PartUsage")))))
    )
  )
  (query (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (range (start 25 15) (end 25 28)) (probe (position 25 15))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "purchaseOnly")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0) (authored-target "buyTicket")
      (outcome (status resolved) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket")))))
    )
  )
  (query (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (range (start 18 26) (end 18 37)) (probe (position 18 26))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::ticketServices"))) (kind featureTyping) (ordinal 0) (authored-target "GeneralView")
      (outcome (status resolved) (target (node (document "memory://snapshot/sysml.library/standard_view_definitions.md") (qualified-name "StandardViewDefinitions::GeneralView")))))
    )
  )
  (query (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (range (start 19 15) (end 19 28)) (probe (position 19 15))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "ticketServices")) (anonymous (kind expose) (ordinal 0))))) (kind viewExpose) (ordinal 0) (authored-target "buyTicket")
      (outcome (status resolved) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::buyTicket")))))
    )
  )
  (query (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (range (start 20 15) (end 20 31)) (probe (position 20 15))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "ticketServices")) (anonymous (kind expose) (ordinal 1))))) (kind viewExpose) (ordinal 0) (authored-target "authorizePayment")
      (outcome (status resolved) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::authorizePayment")))))
    )
  )
  (query (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (range (start 21 15) (end 21 29)) (probe (position 21 15))
    (reference (id (source (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (path (named (kind package) (name "TicketMachineCases")) (named (kind view) (name "ticketServices")) (anonymous (kind expose) (ordinal 2))))) (kind viewExpose) (ordinal 0) (authored-target "MachineService")
      (outcome (status resolved) (target (node (document "memory://snapshot/tests/fixtures/use_case_general_view.sysml") (qualified-name "TicketMachineCases::MachineService")))))
    )
  )
)
~~~
# GENERATED
## diagram.json
~~~json
{
  "schemaVersion": 13,
  "modelDigest": "blake3:c0e48df9c04c17de77a59174c64aa93471597e802bdd06ff4311ecc229bdba17",
  "documents": [
    {
      "uri": "memory://snapshot/tests/fixtures/use_case_general_view.sysml",
      "sourceDomain": "workspace"
    }
  ],
  "sources": [
    {
      "document": 0,
      "range": [
        8,
        13,
        8,
        22
      ]
    },
    {
      "document": 0,
      "range": [
        8,
        25,
        8,
        39
      ]
    },
    {
      "document": 0,
      "range": [
        9,
        16,
        9,
        23
      ]
    },
    {
      "document": 0,
      "range": [
        9,
        26,
        9,
        39
      ]
    },
    {
      "document": 0,
      "range": [
        12,
        16,
        12,
        32
      ]
    },
    {
      "document": 0,
      "range": [
        13,
        25,
        13,
        36
      ]
    },
    {
      "document": 0,
      "range": [
        13,
        39,
        13,
        53
      ]
    },
    {
      "document": 0,
      "range": [
        24,
        9,
        24,
        21
      ]
    }
  ],
  "references": [
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "TicketMachineCases::MachineService"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "TicketMachineCases::TicketMachine"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "TicketMachineCases::authorizePayment"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "TicketMachineCases::buyTicket"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "TicketMachineCases::buyTicket::issueTicket"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "TicketMachineCases::buyTicket::machine"
    },
    {
      "document": 0,
      "kind": "qualified-name",
      "qualifiedName": "TicketMachineCases::purchaseOnly"
    },
    {
      "kind": "relationship",
      "ordinal": 1,
      "relationshipKind": "include-use-case",
      "source": 3
    },
    {
      "kind": "relationship",
      "ordinal": 1,
      "relationshipKind": "includeUseCase",
      "source": 3
    },
    {
      "kind": "relationship",
      "ordinal": 0,
      "relationshipKind": "typing",
      "source": 3
    },
    {
      "kind": "relationship",
      "ordinal": 6,
      "relationshipKind": "typing",
      "source": 4
    },
    {
      "kind": "relationship",
      "ordinal": 0,
      "relationshipKind": "case-subject",
      "source": 5
    },
    {
      "kind": "relationship",
      "ordinal": 3,
      "relationshipKind": "typing",
      "source": 5
    }
  ],
  "selectedView": {
    "reference": 6,
    "kind": "general-view",
    "name": "purchaseOnly",
    "source": 7
  },
  "completeness": {
    "status": "complete",
    "reasons": []
  },
  "projection": {
    "edges": [
      {
        "kind": "case-subject",
        "navigation": 2,
        "origin": 1,
        "provenance": "authored",
        "reference": 11,
        "source": 1,
        "target": 0
      },
      {
        "kind": "include-use-case",
        "navigation": 5,
        "origin": 2,
        "provenance": "authored",
        "reference": 7,
        "source": 0,
        "target": 2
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
        "compartments": [],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "UseCaseUsage",
        "multiplicity": null,
        "name": "buyTicket",
        "notationRole": "usage",
        "owner": null,
        "presentationKey": "p:6d104c15b6d4460dd829b510dbc038e668d7a370a881037ca863a9322fc5a8c0",
        "reference": 3,
        "source": 0,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "resolved",
          "types": [
            {
              "label": "MachineService",
              "reference": 0
            }
          ]
        }
      },
      {
        "compartments": [],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "ReferenceUsage",
        "multiplicity": null,
        "name": "machine",
        "notationRole": "reference-usage",
        "owner": 0,
        "presentationKey": "p:70a5a94c49fe370ee6827d727515281c701cc03938a978d0e097e496a39e75bd",
        "reference": 5,
        "source": 2,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "resolved",
          "types": [
            {
              "label": "TicketMachine",
              "reference": 1
            }
          ]
        }
      },
      {
        "compartments": [],
        "conjugated": false,
        "direction": null,
        "featureDirection": null,
        "metaclass": "UseCaseUsage",
        "multiplicity": null,
        "name": "issueTicket",
        "notationRole": "usage",
        "owner": 0,
        "presentationKey": "p:b95b2fcfd78daca3626c7479334105ebb1e61b0a84088c2d4905888d893b54a3",
        "reference": 4,
        "source": 5,
        "stateSubaction": null,
        "successionGuard": null,
        "typing": {
          "status": "resolved",
          "types": [
            {
              "label": "MachineService",
              "reference": 0
            }
          ]
        }
      }
    ],
    "relationships": [
      {
        "kind": "typing",
        "navigation": 1,
        "provenance": "authored",
        "reference": 9,
        "source": 0,
        "target": {
          "reference": 0,
          "status": "resolved"
        }
      },
      {
        "kind": "includeUseCase",
        "navigation": 4,
        "provenance": "authored",
        "reference": 8,
        "source": 0,
        "target": {
          "reference": 2,
          "status": "resolved"
        }
      },
      {
        "kind": "typing",
        "navigation": 3,
        "provenance": "authored",
        "reference": 12,
        "source": 1,
        "target": {
          "reference": 1,
          "status": "resolved"
        }
      },
      {
        "kind": "typing",
        "navigation": 6,
        "provenance": "authored",
        "reference": 10,
        "source": 2,
        "target": {
          "reference": 0,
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
