package tachiyomi.data.release

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
data class GithubWorkflowRun(
  @SerialName("head_sha") val headSha: String,
  @SerialName("display_title") val title: String,
  @SerialName("artifacts_url") val artifactsUrl: String,
)
