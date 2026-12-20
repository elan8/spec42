# META
~~~ini
description=Synthetic workspace document: metadata annotations on many declarations (benchmark fixture, no external content)
type=file
~~~
# SOURCE
~~~sysml
package Demo {
    attribute def Real;
    metadata def Tag;
    metadata def Owner;

    part def Unit {
        attribute id : Real;
        attribute label : Real;
        attribute weight : Real;
        attribute cost : Real;
        @Tag;
        @Owner;
    }
    part def Assembly :> Unit {
        part u1 : Unit { @Tag; }
        part u2 : Unit { @Owner; }
        part u3 : Unit { @Tag; @Owner; }
        attribute total : Real = id * 2;
        @Tag;
    }
    part def Line {
        attribute a : Real = 1;
        attribute b : Real = a * 2;
        attribute c : Real = b + a;
        @Tag;
        @Owner;
    }
    part def Plant :> Assembly {
        part l1 : Line { @Tag; }
        part l2 : Line { @Owner; }
        attribute capacity : Real = total + 1;
        @Tag;
    }
}
~~~
