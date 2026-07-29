# Preserve successful items from partial or cancelled jobs

Batch editing and multi-result generation do not roll back saved images when another item fails or the user cancels the job. The UI reports each item separately, marks the top-level job as partially completed when outcomes are mixed, and can retry only failed items with the original parameters; preserving expensive completed work is more useful than transactional all-or-nothing behavior for independent image requests.
