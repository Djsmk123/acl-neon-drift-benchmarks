# Contract v2 = every rule in ../v1 plus these. Conftest unions deny rules across
# policy directories, so loading v1 unchanged alongside this file can only add rejections.
package main

deny contains "ensure failed: combo_passed == combo_total" if out.combo_passed != input.params.combo_total

deny contains "ensure failed: output_tokens <= token_budget" if out.output_tokens > input.params.token_budget
