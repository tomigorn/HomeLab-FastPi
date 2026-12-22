"""Tuya ZTH08 clock with temperature/humidity, TS0601 _TZE284_d7lpruvi."""

from zhaquirks.builder import EntityType
from zhaquirks.tuya import TuyaPowerConfigurationCluster2AAA
from zhaquirks.tuya.builder import TuyaQuirkBuilder
from zhaquirks.tuya.tuya_sensor import TuyaTempUnitConvert

# Same datapoints as the built-in _TZE200_cirvgep4 (ZTH08-E) quirk; Zigbee2MQTT groups both IDs.
(
    TuyaQuirkBuilder("_TZE284_d7lpruvi", "TS0601")
    .applies_to("_TZE204_d7lpruvi", "TS0601")
    .tuya_temperature(dp_id=1, scale=10)
    .tuya_humidity(dp_id=2)
    .tuya_dp(
        dp_id=3,
        ep_attribute=TuyaPowerConfigurationCluster2AAA.ep_attribute,
        attribute_name="battery_percentage_remaining",
        converter=lambda x: {0: 50, 1: 100, 2: 200}[x],
    )
    .tuya_enum(
        dp_id=9,
        attribute_name="display_unit",
        enum_class=TuyaTempUnitConvert,
        entity_type=EntityType.CONFIG,
        translation_key="display_unit",
        fallback_name="Display unit",
    )
    .adds(TuyaPowerConfigurationCluster2AAA)
    .tuya_enchantment(data_query_spell=True)
    .skip_configuration()
    .add_to_registry()
)
