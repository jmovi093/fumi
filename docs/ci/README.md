# Activar la integración continua

El flujo está aquí y no en `.github/workflows/` porque el token de `gh` usado para publicar el
repositorio no tiene el permiso `workflow`. Este flujo todavía no se ha ejecutado nunca.

```bash
gh auth refresh -h github.com -s workflow
mkdir -p .github/workflows
git mv docs/ci/ci.yml .github/workflows/ci.yml
git commit -m "ci: activar flujo" && git push
```

El instalador de Windows se genera a mano desde la pestaña Actions (`workflow_dispatch`).
