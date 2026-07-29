# Use Micu-first configuration with separate channel credentials

New installations will default to `https://www.micuapi.ai`, while the base URL remains user-configurable for compatible services. Image2 and Grok use separate credentials and default models because Micu assigns them to distinct service groups; existing `api_key` values migrate to the Image2 credential so adding full channel support does not break current installations.
