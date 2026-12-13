/*
 * Copyright 2016 Hippo Seven
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 *     http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */
package com.hippo.ehviewer.client

import com.ehviewer.core.util.logcat
import com.hippo.ehviewer.EhApplication.Companion.ktorClient
import com.hippo.ehviewer.EhApplication.Companion.noRedirectKtorClient
import com.hippo.ehviewer.bridge.http.ExchangeMethod
import com.hippo.ehviewer.bridge.http.ExchangePlan
import com.hippo.ehviewer.bridge.http.value
import io.ktor.client.request.HttpRequestBuilder
import io.ktor.client.request.forms.FormDataContent
import io.ktor.client.request.header
import io.ktor.client.request.prepareRequest
import io.ktor.client.request.setBody
import io.ktor.client.request.url
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.HttpStatement
import io.ktor.http.ContentType
import io.ktor.http.HttpMethod
import io.ktor.http.ParametersBuilder
import io.ktor.http.content.TextContent
import kotlinx.coroutines.cancel
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.buildJsonObject

val json = Json {
  ignoreUnknownKeys = true
  explicitNulls = false
}

fun HttpRequestBuilder.applyEhConfig(referer: String?, origin: String?) {
  header("Referer", referer)
  header("Origin", origin)
}

suspend inline fun ehRequest(
  url: String,
  referer: String? = null,
  origin: String? = null,
  verbose: Boolean = true,
  builder: HttpRequestBuilder.() -> Unit = {},
) =
  ktorClient
    .prepareRequest(url) {
      applyEhConfig(referer, origin)
      apply(builder)
    }
    .also { if (verbose) logcat("EhRequest") { "Prepared request" } }

suspend inline fun noRedirectEhRequest(
  url: String,
  referer: String? = null,
  origin: String? = null,
  builder: HttpRequestBuilder.() -> Unit = {},
) =
  noRedirectKtorClient
    .prepareRequest(url) {
      applyEhConfig(referer, origin)
      apply(builder)
    }
    .also { logcat("EhRequest") { "Prepared no-redirect request" } }

/**
 * Prepares the request `eh_net::exchange` planned, on the client that follows redirects or on the
 * one that does not. The sign-in credentials fill the form fields marked for them.
 */
internal suspend fun exchangeRequest(
  plan: ExchangePlan,
  username: String? = null,
  password: String? = null,
) =
  (if (plan.followRedirects) ktorClient else noRedirectKtorClient)
    .prepareRequest { applyExchangePlan(plan, username, password) }
    .also {
      logcat("EhRequest") {
        if (plan.followRedirects) "Prepared request" else "Prepared no-redirect request"
      }
    }

/** The URL, `Referer`, `Origin` and form of [plan], as `ehRequest` set them. */
internal fun HttpRequestBuilder.applyExchangePlan(
  plan: ExchangePlan,
  username: String? = null,
  password: String? = null,
) {
  url(plan.url)
  applyEhConfig(plan.referer, plan.origin)
  if (plan.method == ExchangeMethod.POST) {
    formBody { plan.form.forEach { append(it.name, it.value(username, password)) } }
  }
}

suspend inline fun <T> HttpStatement.executeSafely(
  crossinline block: suspend (response: HttpResponse) -> T
) = execute { resp ->
  try {
    block(resp)
  } finally {
    resp.coroutineContext.cancel()
  }
}

inline fun HttpRequestBuilder.formBody(builder: ParametersBuilder.() -> Unit) {
  method = HttpMethod.Post
  val parameters = ParametersBuilder().apply(builder).build()
  setBody(FormDataContent(parameters))
}

inline fun HttpRequestBuilder.jsonBody(builder: JsonObjectBuilder.() -> Unit) {
  method = HttpMethod.Post
  val json = buildJsonObject(builder).toString()
  setBody(TextContent(text = json, contentType = ContentType.Application.Json))
}
