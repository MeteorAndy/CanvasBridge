# Store image-channel credentials in the system vault

Image2 and Grok credentials are stored as separate secrets in the operating-system credential vault, while non-secret service settings remain in the application configuration file. On first use, a legacy plaintext `api_key` is migrated to the Image2 credential and removed from JSON; the frontend receives only configured-state metadata, and blank settings fields mean “leave unchanged” with explicit actions required to replace or delete a credential.
