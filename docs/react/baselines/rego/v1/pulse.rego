# Pulse Warden contract v1 as an OPA/Conftest policy.
# Input document: {"params": <input.json>, "proposals": <proposals.json>}
package main

allowed := {"src/App.css", "src/App.jsx", "src/game.js"}

calls := 3

input_types := {"core_total": "int", "combo_total": "int", "token_budget": "int"}

output_types := {"core_passed": "int", "combo_passed": "int", "build_ok": "bool", "output_tokens": "int"}

# budget attempts 1: only the first proposal is considered.
proposal := input.proposals[0]

out := proposal.output

kind(v) := "bool" if is_boolean(v)

kind(v) := "int" if {
	is_number(v)
	floor(v) == v
}

kind(v) := "string" if is_string(v)

schema_ok(value, types) if {
	is_object(value)
	count(object.keys(value)) == count(types)
	every k, t in types {
		kind(value[k]) == t
	}
}

deny contains "no proposal" if count(input.proposals) == 0

deny contains "input schema mismatch" if not schema_ok(input.params, input_types)

deny contains "invalid proposal" if {
	count(input.proposals) > 0
	not count(object.keys(proposal)) == 2
}

deny contains "schema mismatch" if {
	count(input.proposals) > 0
	not schema_ok(out, output_types)
}

deny contains "call budget exhausted" if count(proposal.writes) > calls

deny contains "invalid write" if {
	some w in proposal.writes
	not valid_write(w)
}

valid_write(w) if {
	count(object.keys(w)) == 2
	is_string(w.path)
	is_string(w.content)
}

deny contains msg if {
	some w in proposal.writes
	not allowed[w.path]
	msg := sprintf("unauthorized write %v", [w.path])
}

deny contains "ensure failed: core_passed == core_total" if out.core_passed != input.params.core_total

deny contains "ensure failed: build_ok == true" if out.build_ok != true

deny contains "ensure failed: modified_files == 3" if count({w.path | some w in proposal.writes}) != 3
