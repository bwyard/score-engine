# Settings of this repository

They are changed here first, and then applied by somebody who may:

```
gh api --method PATCH repos/bwyard/score-engine --input .github/settings/repository.json
gh api repos/bwyard/score-engine/rulesets --jq '.[] | "\(.id) \(.name)"'
gh api --method PUT repos/bwyard/score-engine/rulesets/<id> --input .github/settings/main.json
gh api --method PUT repos/bwyard/score-engine/rulesets/<id> --input .github/settings/versions.json
```

| File | What it says |
|---|---|
| `repository.json` | Only merge commits, and no wiki |
| `main.json` | `main` and `dev` change through pull requests whose checks have passed |
| `versions.json` | A version tag never moves or goes away, because other programs build from it |
