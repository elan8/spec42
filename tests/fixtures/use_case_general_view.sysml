package TicketMachineCases {
    private import StandardViewDefinitions::GeneralView;

    part def TicketMachine;
    part def Passenger;
    part def PaymentService;
    use case def MachineService;

    use case buyTicket : MachineService {
        subject machine : TicketMachine;
        actor passenger : Passenger;
        actor paymentService : PaymentService;
        include authorizePayment;
        include use case issueTicket : MachineService;
    }

    use case authorizePayment : MachineService;

    view ticketServices : GeneralView {
        expose buyTicket::**;
        expose authorizePayment;
        expose MachineService;
    }

    view purchaseOnly : GeneralView {
        expose buyTicket::**;
        filter not (@SysML::PartUsage);
    }
}
