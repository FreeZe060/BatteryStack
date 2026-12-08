// Plugin Stream Deck de BatteryStack : une touche par appareil (ou le plus
// bas), lue sur l'API locale de l'appli (Réglages > Intégrations).
import streamDeck from "@elgato/streamdeck";
import { BatteryAction } from "./actions/battery";

streamDeck.logger.setLevel("info");
streamDeck.actions.registerAction(new BatteryAction());
streamDeck.connect();
