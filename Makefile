PYTHON ?= python3
MODULE ?= M00

.PHONY: doctor bootstrap status gate run smoke bench report verify build lint test
doctor bootstrap status gate run smoke bench report verify build lint:
	$(PYTHON) -m tools.gate $@ --module $(MODULE)

test:
	$(PYTHON) -m tools.test_runner --output reports/test-results.json
