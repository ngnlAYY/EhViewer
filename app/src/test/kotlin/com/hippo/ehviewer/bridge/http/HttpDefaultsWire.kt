package com.hippo.ehviewer.bridge.http

import com.hippo.ehviewer.bridge.WireTable

/** `crates/net/test_data/http_defaults_wire.tsv`, checked by the `eh_net::http_defaults` tests. */
internal object HttpDefaultsWire {
  private val table = WireTable("http_defaults_wire")

  val names: List<String>
    get() = table.names

  fun request(name: String): String = table.request(name)

  val plan: (HttpDefaultsRequest) -> HttpDefaultsPlan = { planHttpDefaults(it, table::nativeCall) }
}
