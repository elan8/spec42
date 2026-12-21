# META
~~~ini
description=Synthetic workspace document: a deep specialization chain with feature subsetting (benchmark fixture, no external content)
type=file
~~~
# SOURCE
~~~sysml
package Demo {
    part def A0 {
        part f0 : A0;
        part w0 :> f0;
        part w1 :> f0;
        part w2 :> f0;
    }
    part def A1 :> A0 {
        part f1 : A1 :> f0;
        part w3 :> f1;
        part w4 :> f1;
        part w5 :> f1;
    }
    part def A2 :> A1 {
        part f2 : A2 :> f1;
        part w6 :> f2;
        part w7 :> f2;
        part w8 :> f2;
    }
    part def A3 :> A2 {
        part f3 : A3 :> f2;
        part w9 :> f3;
        part w10 :> f3;
        part w11 :> f3;
    }
    part def A4 :> A3 {
        part f4 : A4 :> f3;
        part w12 :> f4;
        part w13 :> f4;
        part w14 :> f4;
    }
    part def A5 :> A4 {
        part f5 : A5 :> f4;
        part w15 :> f5;
        part w16 :> f5;
        part w17 :> f5;
    }
    part def A6 :> A5 {
        part f6 : A6 :> f5;
        part w18 :> f6;
        part w19 :> f6;
        part w20 :> f6;
    }
    part def A7 :> A6 {
        part f7 : A7 :> f6;
        part w21 :> f7;
        part w22 :> f7;
        part w23 :> f7;
    }
    part def B :> A7 {
        part x : A7 :> f7;
    }
    part def C :> B {
        part y : A7 :> x;
    }
    part root : C;
}
~~~
