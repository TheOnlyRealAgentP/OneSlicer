# /// script
# requires-python = ">=3.12"
#
# [tool.orcaslicer.plugin]
# name = "What does it cost"
# description = "A page that works out the price of a print."
# author = ""
# version = "1.0.0"
# type = "pages"
# icon = "coin"
# ///
"""A page of its own that works out what a print costs.

Everything happens in the page itself (PAGE below), so this is a good place to start if you know a little about web
pages. The values you type are kept by the page.
"""
import orca

CURRENCY = "$"  # one of: $, €, £, Fr.
PRICE_PER_KG = 20.0  # what one kilogram of your material costs (0 to 1000)
PRICE_PER_HOUR = 0.10  # power and wear for one hour of printing (0 to 100)

PAGE = """
<style>
  body { font-family: sans-serif; margin: 24px; max-width: 480px; }
  label { display: block; margin: 14px 0; }
  input { float: right; width: 120px; font-size: 16px; padding: 6px; text-align: right; }
  #price { font-size: 40px; margin-top: 32px; }
</style>
<h2>What does it cost?</h2>
<label>Weight in gram <input id="gram" type="number" value="50"></label>
<label>Hours <input id="hours" type="number" value="3"></label>
<label>Price for 1 kg <input id="kilo" type="number" value="KILO_HERE"></label>
<label>Price for 1 hour <input id="hour" type="number" value="HOUR_HERE"></label>
<div id="price"></div>
<script>
  const fields = ["gram", "hours", "kilo", "hour"].map((id) => document.getElementById(id));
  function work() {
    const [gram, hours, kilo, hour] = fields.map((field) => Number(field.value) || 0);
    document.getElementById("price").textContent = ((gram / 1000) * kilo + hours * hour).toFixed(2) + " CURRENCY_HERE";
    fields.forEach((field) => localStorage.setItem("price-" + field.id, field.value));
  }
  fields.forEach((field) => {
    field.value = localStorage.getItem("price-" + field.id) ?? field.value;
    field.oninput = work;
  });
  work();
</script>
"""


class PricePage(orca.pages.PagesPluginCapabilityBase):
    def get_name(self):
        return "What does it cost"

    def get_ui(self):
        # The page as one long text, with the values from above put in.
        page = PAGE.replace("KILO_HERE", str(PRICE_PER_KG)).replace("HOUR_HERE", str(PRICE_PER_HOUR))
        return page.replace("CURRENCY_HERE", CURRENCY)


@orca.plugin
class Package(orca.base):
    def register_capabilities(self):
        orca.register_capability(PricePage)
