# Examples

Spec42 ships with five built-in example workspaces. Click any example in the **Examples** section of the Spec42 sidebar to open it.

## timer ⭐ — Start here

A kitchen timer modeled as a SysML v2 state machine. This is the recommended first example.

- Demonstrates `part def`, `state def`, transitions, and timing attributes.
- Suggested view: **General View**.

## drone — Architecture + views

A surveillance quadrotor drone, the broadest example and a walkthrough of modelling in Spec42:
subsystems and their port connections, a take-off mass rolled up from each subsystem, the
flight-mode state machine, the missions as use cases, and the requirements with what satisfies
them.

- Demonstrates `port def`, `connection def`, interface definitions, `state def`, use cases and
  `satisfy`.
- Views in `Views.sysml`: **General View** of the structure and of the missions,
  **Interconnection View**, **State Transition View**, a requirements table and a satisfaction
  matrix. Its README walks through the model in the text.

## webshop — Requirements + behavior

An e-commerce system combining requirements, behavior, and structural parts.

- Demonstrates `requirement def`, `satisfy requirement`, and `action def`.
- Suggested view: **General View**.

## intersection — State behavior

A traffic light intersection modeled as concurrent state machines.

- Demonstrates nested `state def`, transitions, and `do` actions.
- Suggested view: **State Transition View**.

## office — Compact model

A small office system showing how to keep models concise.

- Good template for starting your own model from scratch.
- Suggested view: **General View**.
