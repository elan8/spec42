library package Spec42ViewRenderings {
    doc /* Rendering choices for Spec42 relationship matrices. */

    abstract rendering asRelationshipMatrix :> Views::renderings;
    abstract rendering satisfactionLinks :> Views::renderings;
    abstract rendering verificationLinks :> Views::renderings;
    abstract rendering derivationLinks :> Views::renderings;
    abstract rendering sourceRows :> Views::renderings;
    abstract rendering targetRows :> Views::renderings;

    rendering asSatisfactionMatrix :> asRelationshipMatrix, satisfactionLinks, targetRows;
    rendering asVerificationMatrix :> asRelationshipMatrix, verificationLinks, targetRows;
    rendering asDerivationMatrix :> asRelationshipMatrix, derivationLinks, sourceRows;
}
