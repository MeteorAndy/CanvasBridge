# Route models and sizes automatically with a validated override

Users choose an Image2 or Grok channel and an automatic, preset, or custom requested size. The backend infers automatic sizes from the prompt, upgrades Image2 2K/4K generation to `gpt-image-2-pro`, limits those requests to one result, rejects 4K reference workflows, and maps Grok requests to its resolution and aspect-ratio controls before optional local normalization; an advanced model override remains available but cannot bypass these capability checks.
