# Context

CanvasBridge — an independent Tauri 2 desktop app (React 19 + TypeScript frontend,
Rust backend) for OpenAI-compatible, Gemini, and xAI image APIs. It is designed
for nontechnical creators. UI language is Chinese (zh-CN).

## Glossary

### Theme

- **Theme preference** (主题设置): the value the user picks in Settings — one of
  `light`, `dark`, or `auto`. This is what is persisted and what the user controls.
  It says *how the theme should be decided*, not what the result is.

- **Resolved theme** (生效主题): the concrete `light` or `dark` value actually
  applied to the DOM. When the preference is `auto`, the resolved theme is computed
  from the OS via `prefers-color-scheme`. This is the only thing the visual layer
  (CSS variables) ever cares about.

- **Theme preference ≠ resolved theme**: a user with preference `auto` on a dark OS
  has resolved theme `dark`. The two must never be conflated.

### Service configuration

- **Image service credentials**: the API key for the active protocol and base URL.
  Existing keys still use the Image2 credential slot during migration.

- **Grok credentials**: separate, optional credentials for the Grok channel.
  _Avoid_: reusing Image2 credentials

- **API base URL**: the configurable endpoint for the active protocol. New
  installs currently include MicuAPI as a convenience default, but the product is
  provider-independent and has no affiliation with that service.

### Image workflows

- **Generation** (文生图): creates image results from a text prompt without using
  reference images.

- **Single-image edit** (单图编辑): applies an instruction to one source image and
  produces one edited result.

- **Batch edit** (批量编辑): applies the same instruction independently to multiple
  source images, producing a separate result for each source image.
  _Avoid_: multi-reference edit, image fusion

- **Multi-reference generation** (多图参考): consumes 2–10 reference images
  together and produces one new result that combines their requested traits.
  _Avoid_: batch edit

- **Edit mask** (编辑蒙版): an optional alpha PNG matching the source image
  dimensions; transparent pixels identify the editable region and opaque pixels
  identify content to preserve. It is available only when the selected channel
  supports masked editing.

### Image channels

- **Image protocol**: the request and response format for the active service.
  The `image2` channel identifier is retained for compatibility with saved data.

- **Grok channel**: a legacy integration retained in internal data structures for
  compatibility. It is disabled in the current product and must not be exposed in
  the UI or accepted by backend commands.

- **Verified channel** (已验证通道): a configuration whose credentials were
  accepted by the configured model list endpoint. Individual model operations
  depend on the provider's capabilities and permissions.

- **Unverified channel** (未验证通道): a configuration saved without a successful
  model list request, including manual model entry.
  _Avoid_: treating temporary network failure as invalid credentials

### Image results

- **Saved image result** (已保存结果): a validated image that the application has
  written to the gallery, identified by its file path and accompanied by actual
  dimensions, byte size, model, requested size, notes, and errors.
  _Avoid_: transient base64 result

- **Gallery** (图库): the user-configurable output location that owns all saved
  image results. Fresh installations use `micu-out` under the system Pictures
  directory.

- **Job history** (任务历史): persisted image-job parameters, item outcomes,
  routing notes, errors, and links to saved image results. It may retain local
  source paths for retry but never stores channel credentials.

- **Source reference** (源文件引用): the absolute path of an input image used by
  a saved job. The gallery does not copy the source file, so a retry can fail if
  the source has moved or been deleted.
  _Avoid_: managed source copy

- **Requested size** (请求尺寸): the dimensions selected by the user or inferred
  from the prompt before channel-specific routing.

- **Actual size** (实际尺寸): the dimensions read from the saved image. It may
  differ from the requested size because of channel behavior or fallback routing.
  _Avoid_: treating the requested size as proof of output dimensions

- **Fallback result** (降级结果): a saved image produced through a fallback route
  after the requested route failed. It is successful output, but must retain the
  fallback reason and state whether the requested size was honored.
  _Avoid_: silently treating it as an exact result

- **Output format** (输出格式): the encoded file format of a saved image result.
  `auto` preserves the service response format; PNG, JPEG, or WebP requests may
  require local conversion when the service returns a different format.

- **Model quality** (模型质量): an optional instruction passed to the image model
  that can affect generation quality or cost.
  _Avoid_: encoding quality, compression

- **Encoding quality** (编码质量): the JPEG or WebP compression setting applied to
  a saved file. It does not change how the image model interprets the prompt.
  _Avoid_: model quality

### Execution

- **Image job** (图像任务): one user-started generation, single-image edit, batch
  edit, or multi-reference generation operation. Only one image job may be active
  in a window at a time.

- **Batch item** (批量项): one source image and its independent result within a
  batch-edit image job. Cancelling the image job also cancels pending batch items.

- **Request routing** (请求路由): selection of the endpoint, input parameters,
  and concurrency policy from the chosen protocol, model, and requested size.
  The configured model or explicit per-job selection is passed through at every size.

- **Completed job** (已完成任务): every requested item produced a saved image
  result.

- **Partially completed job** (部分完成任务): at least one requested item produced
  a saved image result and at least one item failed or was cancelled. Successful
  results remain in the gallery and failed items may be retried independently.
  _Avoid_: reporting the whole job as successful

- **Failed job** (失败任务): no requested item produced a saved image result.

- **Cancelled job** (已取消任务): the user stopped the job before all items
  completed. Results saved before cancellation remain in the gallery.
