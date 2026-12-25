Feature: Continuation handling reports its transition boundaries
  Scenario: A continuation line that keeps a code span open
    Given a checklist item whose inline code span is still open at end of line
    When the next source line continues the span without closing it
    Then the continuation boundary reports the mode it held on entry
    And the span-state boundary reports that the span is still open

  Scenario: A continuation line defers with no open span and a later line opens one
    Given a bullet item that deferred with no open code span
    When the next source line opens a code span without closing it
    Then the span-state boundary reports a close-and-reopen outcome
    And a reopen boundary is reported beneath the same continuation boundary

  Scenario: Observation does not change the formatted output
    Given a document with a code span that crosses three source lines
    When it is wrapped with and without a subscriber installed
    Then both runs produce the same lines
