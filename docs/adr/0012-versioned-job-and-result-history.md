# Persist versioned job history without copying source images

The gallery index will version and persist image jobs alongside their saved results, including prompts, workflow, channel, model, parameters, per-item outcomes, notes, errors, and absolute source paths needed for retry, but never credentials or request headers. Existing entries migrate to completed single-result jobs; source files are referenced rather than copied, and deleting a result removes only that output while deleting a job removes all of its outputs and metadata.
