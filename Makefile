PYTHON ?= python3
MODULE ?= auto

.PHONY: doctor bootstrap status gate run smoke bench report verify build lint test tracker
doctor bootstrap status gate run smoke bench report verify build lint tracker:
	$(PYTHON) -m tools.gate $@ --module $(MODULE)

test:
	$(PYTHON) -m tools.test_runner --through PLAN --output reports/test-results.json

.PHONY: develop
develop:
	python3 -m tools.develop --module $(MODULE)
