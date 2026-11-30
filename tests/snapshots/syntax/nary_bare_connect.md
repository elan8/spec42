# META
~~~ini
description=The ConnectionUsage alternative connect (e1, e2, e3) recovers in a part definition body; n-ary ends parse on connection ... connect (...)
type=file
~~~
# SOURCE
~~~sysml
package Connections {
    part def A { port p; port r; }
    part def B { port q; }
    part def System {
        part a : A;
        part b : B;
        connect (a.p, b.q, a.r);
    }
}
~~~
# DIAGNOSTICS
~~~sexpr
(fixture-diagnostics
  (document "memory://snapshot/nary_bare_connect.md"
    (diagnostics
    )
  )
)
~~~
# SMG
~~~sexpr
(semantic-model
  (publication (phase resolved) (completeness complete) (has-evaluation false) (source-digest "blake3:9b32fb8010a0d4928b8f9b6ab739e25635ef1c58e7d7ace43762210d14ee0a4e"))
  (declarations
    (declaration (id (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections"))) (kind package) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A"))) (kind part-def) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A::p"))) (kind port) (membership (kind feature) (visibility default)))
    (declaration (id (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A::r"))) (kind port) (membership (kind feature) (visibility default)))
    (declaration (id (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::B"))) (kind part-def) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::B::q"))) (kind port) (membership (kind feature) (visibility default)))
    (declaration (id (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System"))) (kind part-def) (membership (kind owning) (visibility default)))
    (declaration (id (node (document "memory://snapshot/nary_bare_connect.md") (path (named (kind package) (name "Connections")) (named (kind part-def) (name "System")) (anonymous (kind bare-connect) (ordinal 0))))) (kind bare-connect) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (memberAccessOperand (reference "a::p")) (memberAccessOperand (reference "b::q")) (memberAccessOperand (reference "a::r")))))
    (declaration (id (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System::a"))) (kind part) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "A")))))
    (declaration (id (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System::b"))) (kind part) (membership (kind feature) (visibility default)) (authored (membership (kind feature) (visibility default)) (relationships (featureTyping (reference "B")))))
  )
  (references
    (reference (id (source (node (document "memory://snapshot/nary_bare_connect.md") (path (named (kind package) (name "Connections")) (named (kind part-def) (name "System")) (anonymous (kind bare-connect) (ordinal 0))))) (kind memberAccessOperand) (ordinal 0))
      (authored-target "a::p")
      (outcome (status resolved) (target (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A::p")))))
    (reference (id (source (node (document "memory://snapshot/nary_bare_connect.md") (path (named (kind package) (name "Connections")) (named (kind part-def) (name "System")) (anonymous (kind bare-connect) (ordinal 0))))) (kind memberAccessOperand) (ordinal 1))
      (authored-target "b::q")
      (outcome (status resolved) (target (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::B::q")))))
    (reference (id (source (node (document "memory://snapshot/nary_bare_connect.md") (path (named (kind package) (name "Connections")) (named (kind part-def) (name "System")) (anonymous (kind bare-connect) (ordinal 0))))) (kind memberAccessOperand) (ordinal 2))
      (authored-target "a::r")
      (outcome (status resolved) (target (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A::r")))))
    (reference (id (source (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System::a"))) (kind featureTyping) (ordinal 0))
      (authored-target "A")
      (outcome (status resolved) (target (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A")))))
    (reference (id (source (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System::b"))) (kind featureTyping) (ordinal 0))
      (authored-target "B")
      (outcome (status resolved) (target (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::B")))))
  )
  (relationships
    (relationship (kind memberAccessOperand) (source (node (document "memory://snapshot/nary_bare_connect.md") (path (named (kind package) (name "Connections")) (named (kind part-def) (name "System")) (anonymous (kind bare-connect) (ordinal 0))))) (target (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A::p"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/nary_bare_connect.md") (path (named (kind package) (name "Connections")) (named (kind part-def) (name "System")) (anonymous (kind bare-connect) (ordinal 0))))) (kind memberAccessOperand) (ordinal 0)))
    (relationship (kind memberAccessOperand) (source (node (document "memory://snapshot/nary_bare_connect.md") (path (named (kind package) (name "Connections")) (named (kind part-def) (name "System")) (anonymous (kind bare-connect) (ordinal 0))))) (target (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::B::q"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/nary_bare_connect.md") (path (named (kind package) (name "Connections")) (named (kind part-def) (name "System")) (anonymous (kind bare-connect) (ordinal 0))))) (kind memberAccessOperand) (ordinal 1)))
    (relationship (kind memberAccessOperand) (source (node (document "memory://snapshot/nary_bare_connect.md") (path (named (kind package) (name "Connections")) (named (kind part-def) (name "System")) (anonymous (kind bare-connect) (ordinal 0))))) (target (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A::r"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/nary_bare_connect.md") (path (named (kind package) (name "Connections")) (named (kind part-def) (name "System")) (anonymous (kind bare-connect) (ordinal 0))))) (kind memberAccessOperand) (ordinal 2)))
    (relationship (kind typing) (source (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System::a"))) (target (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System::a"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind typing) (source (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System::b"))) (target (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::B"))) (provenance authored) (authored-reference (source (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System::b"))) (kind featureTyping) (ordinal 0)))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A::p"))) (target (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A::r"))) (target (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::B::q"))) (target (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::B"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/nary_bare_connect.md") (path (named (kind package) (name "Connections")) (named (kind part-def) (name "System")) (anonymous (kind bare-connect) (ordinal 0))))) (target (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System::a"))) (target (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System"))) (provenance implied))
    (relationship (kind typeFeaturing) (source (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System::b"))) (target (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System"))) (provenance implied))
  )
  (evaluation
  )
)
~~~
# TYPES
~~~sexpr
(types
    (declaration (id (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A")))
      (subtype (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System::a")) (scopes any))
    )
    (declaration (id (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A::p")))
      (featured-by (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A")))
    )
    (declaration (id (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A::r")))
      (featured-by (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A")))
    )
    (declaration (id (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::B")))
      (subtype (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System::b")) (scopes any))
    )
    (declaration (id (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::B::q")))
      (featured-by (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::B")))
    )
    (declaration (id (node (document "memory://snapshot/nary_bare_connect.md") (path (named (kind package) (name "Connections")) (named (kind part-def) (name "System")) (anonymous (kind bare-connect) (ordinal 0)))))
      (featured-by (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System")))
    )
    (declaration (id (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System::a")))
      (featured-by (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System")))
      (type (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A")) (provenance authored))
      (effective-type (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A")) (source direct))
      (supertype (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A")) (scopes any))
    )
    (declaration (id (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System::b")))
      (featured-by (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System")))
      (type (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::B")) (provenance authored))
      (effective-type (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::B")) (source direct))
      (supertype (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::B")) (scopes any))
    )
)
~~~
# CONNECTIONS
~~~sexpr
(connections
  (connector (id (node (document "memory://snapshot/nary_bare_connect.md") (path (named (kind package) (name "Connections")) (named (kind part-def) (name "System")) (anonymous (kind bare-connect) (ordinal 0))))) (kind connection) (end bare (feature-chain (root (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System::a"))) (terminal (resolved (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A::p")))) (path (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System::a")) (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A::p"))) "a::p")) (end bare (feature-chain (root (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System::b"))) (terminal (resolved (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::B::q")))) (path (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System::b")) (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::B::q"))) "b::q")) (end bare (feature-chain (root (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System::a"))) (terminal (resolved (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A::r")))) (path (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System::a")) (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A::r"))) "a::r")))
)
~~~
# NAVIGATION
~~~sexpr
(navigation
  (query (document "memory://snapshot/nary_bare_connect.md") (range (start 6 17) (end 6 20)) (probe (position 6 17))
    (reference (id (source (node (document "memory://snapshot/nary_bare_connect.md") (path (named (kind package) (name "Connections")) (named (kind part-def) (name "System")) (anonymous (kind bare-connect) (ordinal 0))))) (kind memberAccessOperand) (ordinal 0) (authored-target "a::p")
      (outcome (status resolved) (target (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A::p")))))
    )
  )
  (query (document "memory://snapshot/nary_bare_connect.md") (range (start 6 22) (end 6 25)) (probe (position 6 22))
    (reference (id (source (node (document "memory://snapshot/nary_bare_connect.md") (path (named (kind package) (name "Connections")) (named (kind part-def) (name "System")) (anonymous (kind bare-connect) (ordinal 0))))) (kind memberAccessOperand) (ordinal 1) (authored-target "b::q")
      (outcome (status resolved) (target (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::B::q")))))
    )
  )
  (query (document "memory://snapshot/nary_bare_connect.md") (range (start 6 27) (end 6 30)) (probe (position 6 27))
    (reference (id (source (node (document "memory://snapshot/nary_bare_connect.md") (path (named (kind package) (name "Connections")) (named (kind part-def) (name "System")) (anonymous (kind bare-connect) (ordinal 0))))) (kind memberAccessOperand) (ordinal 2) (authored-target "a::r")
      (outcome (status resolved) (target (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A::r")))))
    )
  )
  (query (document "memory://snapshot/nary_bare_connect.md") (range (start 4 17) (end 4 18)) (probe (position 4 17))
    (reference (id (source (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System::a"))) (kind featureTyping) (ordinal 0) (authored-target "A")
      (outcome (status resolved) (target (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::A")))))
    )
  )
  (query (document "memory://snapshot/nary_bare_connect.md") (range (start 5 17) (end 5 18)) (probe (position 5 17))
    (reference (id (source (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::System::b"))) (kind featureTyping) (ordinal 0) (authored-target "B")
      (outcome (status resolved) (target (node (document "memory://snapshot/nary_bare_connect.md") (qualified-name "Connections::B")))))
    )
  )
)
~~~
