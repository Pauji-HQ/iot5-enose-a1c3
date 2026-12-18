use crate::config::{AppConfig, SecretConfig};
use crate::db::{evaluasi_alarm_platform, sekarang_ms, Db};
use crate::ota::{OtaAckPayload, SharedOtaAck};
use crate::penerimaan::{proses, tolak};
use crate::validasi::Validasi;
use rumqttc::{Client, Event, MqttOptions, Packet, QoS, Transport};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub enum MqttCommand {
    Publish {
        topic: String,
        payload: Vec<u8>,
        qos: QoS,
    },
}

pub enum MqttUiEvent {
    Connected,
    Disconnected(String),
    DatabaseUpdated,
}

fn subscribe_all(client: &Client, tenant: &str) {
    let topics = [
        format!("iot5/{tenant}/+/telemetry/#"),
        format!("iot5/{tenant}/+/state/#"),
        format!("iot5/{tenant}/+/event/#"),
        format!("iot5/{tenant}/+/ota/status"),
        format!("iot5/{tenant}/+/ota/ack"),
    ];
    for topic in topics {
        let _ = client.subscribe(topic, QoS::AtLeastOnce);
    }
}

pub fn start_mqtt_worker(
    cfg: AppConfig,
    secret: SecretConfig,
    db: Db,
    validasi: Arc<Validasi>,
    tx_ui: Sender<MqttUiEvent>,
    shared_ack: SharedOtaAck,
    egui_ctx: eframe::egui::Context,
) -> Sender<MqttCommand> {
    let (tx_cmd, rx_cmd) = channel::<MqttCommand>();

    let suffix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let client_id = format!("{}-{}", cfg.broker.client_id, suffix);

    let mut mqttoptions = MqttOptions::new(client_id, &cfg.broker.host, cfg.broker.port);
    mqttoptions.set_credentials(secret.mqtt_user, secret.mqtt_pass);
    mqttoptions.set_keep_alive(Duration::from_secs(cfg.broker.keep_alive_s));
    if cfg.broker.tls {
        mqttoptions.set_transport(Transport::tls_with_default_config());
    }

    let (client, mut connection) = Client::new(mqttoptions, 128);
    let pub_client = client.clone();

    thread::spawn(move || {
        while let Ok(cmd) = rx_cmd.recv() {
            match cmd {
                MqttCommand::Publish {
                    topic,
                    payload,
                    qos,
                } => {
                    let _ = pub_client.publish(topic, qos, false, payload);
                }
            }
        }
    });

    let tenant = cfg.langganan.tenant.clone();
    thread::spawn(move || {
        subscribe_all(&client, &tenant);

        for notification in connection.iter() {
            match notification {
                Ok(Event::Incoming(Packet::ConnAck(_))) => {
                    subscribe_all(&client, &tenant);
                    let _ = tx_ui.send(MqttUiEvent::Connected);
                    egui_ctx.request_repaint();
                }
                Ok(Event::Incoming(Packet::Publish(publish))) => {
                    let ts_now = sekarang_ms();
                    if publish.topic.ends_with("/ota/ack") {
                        match serde_json::from_slice::<OtaAckPayload>(&publish.payload) {
                            Ok(ack) => {
                                if let Ok(guard) = shared_ack.lock() {
                                    if let Some(ref sender) = *guard {
                                        let _ = sender.send(ack);
                                    }
                                }
                            }
                            Err(_) => {
                                if let Ok(conn) = db.lock() {
                                    let _ = tolak(
                                        &conn,
                                        ts_now,
                                        &publish.topic,
                                        &publish.payload,
                                        "json_tidak_sah",
                                    );
                                }
                                let _ = tx_ui.send(MqttUiEvent::DatabaseUpdated);
                                egui_ctx.request_repaint();
                            }
                        }
                        continue;
                    }

                    if let Ok(mut conn) = db.lock() {
                        let _ = proses(
                            &mut conn,
                            &validasi,
                            &tenant,
                            &publish.topic,
                            &publish.payload,
                            ts_now,
                        );
                        let _ = evaluasi_alarm_platform(&conn, &cfg);
                    }
                    let _ = tx_ui.send(MqttUiEvent::DatabaseUpdated);
                    egui_ctx.request_repaint();
                }
                Err(e) => {
                    let _ = tx_ui.send(MqttUiEvent::Disconnected(e.to_string()));
                    egui_ctx.request_repaint();
                    thread::sleep(Duration::from_secs(2));
                }
                _ => {}
            }
        }
    });

    tx_cmd
}