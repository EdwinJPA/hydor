# Decisions

## Resolved by the repository

| Decision | Answer | Source |
| --- | --- | --- |
| Plataformas | Cinco binarios | ADR-0014, CON-4 |
| Canal | GitHub Releases, con scripts de instalación | ADR-0014 |
| Firma | Windows y macOS desde la primera versión | `hydor-architecture/grill-me.md`, Q11 |
| Actualización | Volver a ejecutar el script | ADR-0014 |
| Revisión final | Con otros agentes, también de seguridad | Q4 |

## Phases

- context: pendiente, por las brechas bloqueantes
- proposal: Repository
- specs: Repository
- design: pendiente de Q1 y Q2
- test-plan: Repository
- tasks: Repository

## Questions

### Q1 (design): ¿Con qué proveedor se firma en Windows?

- A. Azure Artifact Signing (recommended): firma desde GitHub Actions sin guardar un certificado. Hay que comprobar antes si admite tu país y tipo de cuenta.
- B. Certificado OV en la nube de una autoridad certificadora: disponible en más países, normalmente más caro.
- C. Retrasar el binario de Windows: contradice CON-4 y habría que cambiarla.

**Answer:**

### Q2 (context): ¿Será privado el repositorio de código?

- A. Privado, con un repositorio público solo para releases (recommended): encaja con una licencia comercial.
- B. Público: más simple, pero el código queda a la vista.
- C. Privado, con releases privados: solo se instala con acceso al repositorio.

**Answer:**

### Q3 (context): ¿Con qué licencia se publica el primer binario?

- A. Licencia de evaluación, gratuita y con límites (recommended): permite probar el MVP sin cerrar el modelo comercial.
- B. Licencia comercial definitiva: exige decidir precio y condiciones antes de publicar.
- C. Código abierto: contradice «Software propietario» de `README.md`.

**Answer:** C, con licencia MIT: «licencia, mit, abierto para todos» (2027-01-01). Sustituye al plan de licencia comercial.

## Accepted assumptions

Ninguna.

## Later questions

Ninguna.

**Status:** Blocked: faltan Q1 y Q2
