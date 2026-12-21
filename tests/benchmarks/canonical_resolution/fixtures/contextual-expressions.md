# META
~~~ini
description=Synthetic workspace document: many contextual expression rows through specialization contexts (benchmark fixture, no external content)
type=file
~~~
# SOURCE
~~~sysml
package Demo {
    part def Base {
        attribute a0 default = 1;
        attribute a1 default = a0 * 2;
        attribute a2 default = a1 * 2;
        attribute a3 default = a2 * 2;
        attribute b0 default = a0 + a1;
        attribute b1 default = a1 + a2;
        attribute b2 default = a2 + a3;
        attribute c default = 1;
    }
    part def L :> Base { attribute :>> a0 = 10; }
    part def R :> Base { attribute :>> a0 = 20; }
    part def C0 :> L, R;
    part def C1 :> L { attribute :>> a1 = 30; }
    part def C2 :> R { attribute :>> a2 = 40; }
    part def C3 :> C1, C2;
    part def C4 :> C0 { attribute :>> a3 = 50; }
    part def C5 :> C3, C4 { attribute :>> b0 = 60; }
    part def C6 :> Base { attribute :>> a0 = 70; }
    part def C7 :> C6 { attribute :>> a1 = 80; }
    part c0 : C5;
    part c1 : C7;
}
~~~
