# Triage

## Why

Hydor tiene la documentación inicial, pero su diseño contiene contradicciones y huecos (H1 a H18 en `context.md`) que hoy se corrigen en papel y después costarían migraciones del state, del lock y de los packs. Falta además una arquitectura publicada de la que salgan los cambios de implementación.

## What Changes

**In scope:**

- Arquitectura completa del MVP, con cuatro mejoras sobre los ADR 0002 y 0006.
- Correcciones de los contratos de `docs/specs/`.
- Hoja de ruta de M0 a M4 y cambios de implementación de M0 y M1.

**Out of scope:**

- Código de producto.
- Detalle de los cambios de M2 a M4.
- La aplicación gráfica y el registro público de packs.

## Classification

- **Type:** new system
- **Areas:** línea de comandos, núcleo, integración con git, integración con Claude Code, distribución
- **Size, risk, reversibility:** grande; riesgo alto en pérdida de datos del usuario y en ejecución de código de terceros; reversible mientras no haya usuarios

## Significance

1. Responsabilidad de un componente: yes. El plan pasa del target al núcleo.
2. Contrato publicado: yes. Cambian `docs/specs/`.
3. Dueño, modelo o almacén de un dato: yes. Cambian el state y quién escribe `hydor.lock`.
4. Tecnología sin ADR: yes. Edición de JSON y distribución.
5. NFR publicado: yes. Se publican por primera vez.
6. Límite de confianza: yes. La confianza cubre más recursos.
7. ADR aceptado: yes. Se reemplazan ADR-0002 y ADR-0006.

## Route

Full.

## Artifact plan

- domain: Required
- strategy: Required
- c4: Required
- clients: Required
- data: Required
- contracts: Required
- infrastructure: Required
- crosscutting: Required
- risks: Required
- roadmap: Required

## Stakeholders

- **Decides:** Edwin J. Páez, autor del producto
- **Affected:** equipos que usan Claude Code y autores de packs
