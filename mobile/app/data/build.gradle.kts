// Google Play installs this pack together with the app: printer profiles, pages, translations, Python (one file, resources.zip)
plugins { id("com.android.asset-pack") }

assetPack {
    packName.set("data")
    dynamicDelivery { deliveryType.set("install-time") }
}
