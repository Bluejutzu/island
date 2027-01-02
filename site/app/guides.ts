// Guides for apps that need something else first. What's said of Home Assistant and ntfy comes from
// their own docs, which each part links to. What the island does is in ../../src/connect/home.rs and
// ../../src/connect/ntfy.rs.

export interface Guide {
  title: string;
  /** What leads here from the top of the page. */
  link: string;
  about: string;
  parts: {
    title: string;
    says: (string | { steps: string[] } | { list: string[] } | { code: string })[];
    /** Whoever has all that's above it can go here with these words. */
    skip?: string;
  }[];
}

export const GUIDES: Record<string, Guide> = {
  "home-assistant": {
    title: "From nothing to your island",
    link: "New to Home Assistant? Start here",
    about: "You don’t have to know anything about it.",
    parts: [
      {
        title: "What it is",
        says: [
          "Home Assistant is a free program that brings your smart devices together, such as lights, thermometers, door sensors and plugs. It runs in your home.",
          "It’s for you if you have such devices, or want some. If you have no smart devices, you don’t need it.",
        ],
      },
      {
        title: "What you need",
        says: [
          "It has to be running all the time, on something at home that stays on. These are [ways Home Assistant recommends](https://www.home-assistant.io/installation/):",
          {
            list: [
              "**Its own box, the easiest way.** [Home Assistant Green](https://www.home-assistant.io/green/) comes with everything installed. Plug in power and a network cable.",
              "**A Raspberry Pi 4 or 5.** It needs 2 GB of memory and a card with at least 32 GB. Here’s [how to set it up](https://www.home-assistant.io/installation/raspberrypi/).",
              "**A virtual machine on a Windows PC.** You need nothing new, so it’s good for trying it out. But it’s only there while that PC is on. Here’s [how to set it up](https://www.home-assistant.io/installation/windows/).",
            ],
          },
        ],
      },
      {
        title: "First start",
        says: [
          {
            steps: [
              "Open `http://homeassistant.local:8123` in a browser at home. If nothing’s there, try `http://homeassistant.local`, which newer versions use. The first start can take 20 minutes or more.",
              "Click *Create my smart home* and make an account. It’s only for your home. Here are [all the steps](https://www.home-assistant.io/getting-started/onboarding/).",
              "Go to *Settings › Devices & services*. What it found by itself is under *Discovered*, where you click *Add*. For everything else there’s *Add integration*. Here’s [more about that](https://www.home-assistant.io/getting-started/integration/).",
            ],
          },
        ],
      },
      {
        title: "Connect it",
        skip: "I have it already, go to connecting",
        says: [
          {
            steps: [
              "Open the settings of the island, go to *Apps* and pick *Home Assistant*.",
              "Click *Connect*. Your browser opens, where you sign in to Home Assistant.",
            ],
          },
          "Is it at another address? Open Home Assistant in your browser and copy the address from there, such as `http://192.168.1.20:8123`. Then click *Connect*.",
        ],
      },
      {
        title: "Choose what’s on the card",
        says: [
          "Everything a device measures or does is an entity of its own in Home Assistant, such as the temperature of a thermometer. Those with the label *Island* are on the card.",
          {
            steps: [
              "In Home Assistant, go to *Settings › Areas, labels & zones › Labels* and click *Create label*. Call it `Island`. Here’s [more about labels](https://www.home-assistant.io/docs/organizing/labels/).",
              "Go to *Settings › Devices & services › Entities* and click what you want to see, such as the temperature of your living room.",
              "Click *Settings* in the top right corner, add the label *Island* and click *Update*. Here’s [what else is there](https://www.home-assistant.io/docs/configuration/customizing-entities/).",
            ],
          },
          "The label has to be on the entity itself, not on its device or area. Up to eight show.",
        ],
      },
      {
        title: "See it on the island",
        says: ["Open the island and go to the page *Yours*. The card is there and always up to date. The island only shows things, it can’t switch them."],
      },
      {
        title: "Get notifications",
        says: [
          "What comes up under *Notifications* in Home Assistant also comes up on the island. An automation can put something there. This one tells you when the washing machine is done, if it’s on a plug that measures power:",
          {
            code: `alias: The washing machine is done
triggers:
  - trigger: numeric_state
    entity_id: sensor.washing_machine_power
    below: 5
    for: "00:05:00"
actions:
  - action: persistent_notification.create
    data:
      title: Washing machine
      message: The washing machine is done`,
          },
          {
            steps: [
              "Go to *Settings › Automations & scenes*, click *Create automation* and then *Create new automation*. Here’s [more about the editor](https://www.home-assistant.io/docs/automation/editor/).",
              "Open the menu, pick *Edit in YAML* and paste the lines from above.",
              "Put the entity of your own plug in place of `sensor.washing_machine_power`, and click *Save*.",
            ],
          },
          "Notifications that are only sent to a phone, with `notify.mobile_app_…`, don’t come up on the island. It has to be [persistent_notification.create](https://www.home-assistant.io/actions/persistent_notification.create/).",
        ],
      },
      {
        title: "If it doesn’t work",
        says: [
          {
            list: [
              "**It isn’t found.** Open Home Assistant in a browser on this PC. If it’s there, copy its address and click *Connect* again. If it isn’t, it’s not running.",
              "**You’re on another network.** This PC has to be on the same network as Home Assistant, so not on the Wi-Fi for guests. From elsewhere it only works if yours has an address with `https`.",
              "**Nothing’s on the card.** See if the label is on the entity and not on its device, and if it’s called *Island*.",
              "**No notifications.** See if it’s under *Notifications* in Home Assistant. If it’s not there, the automation didn’t run or sends it somewhere else. Only new ones come up.",
            ],
          },
        ],
      },
      {
        title: "Disconnect it",
        says: [
          "In the settings of the island, go to *Apps*, pick *Home Assistant* and click *Disconnect*. That deletes the key on your PC and in Home Assistant. Your labels stay until you delete them.",
        ],
      },
    ],
  },
  ntfy: {
    title: "Your first message",
    link: "New to ntfy? Start here",
    about: "It takes two minutes, and you don’t need an account.",
    parts: [
      {
        title: "What it is",
        says: [
          "ntfy is a [free service](https://docs.ntfy.sh/) for short messages from programs. A script sends one to a topic, and whoever listens to that topic gets it, such as your island or your phone.",
          "It’s for you if something should tell you when it’s done, such as a backup. If you don’t write scripts or run a server, you don’t need it.",
        ],
      },
      {
        title: "Choose a topic",
        says: [
          "A topic is only a name you make up, with letters, numbers, `-` and `_`. You don’t have to set it up anywhere.",
          "**Anyone who knows the name can read it and send to it.** So pick one that nobody guesses, such as `backup-` and a few random letters, and never send passwords. Here’s [what ntfy says about that](https://docs.ntfy.sh/publish/).",
        ],
      },
      {
        title: "Connect it",
        skip: "I have a topic already, go to connecting",
        says: [
          {
            steps: [
              "Copy the address of your topic, which is `ntfy.sh/` and its name, such as `ntfy.sh/my-topic`.",
              "Open the settings of the island, go to *Apps* and pick *ntfy*.",
              "Click *Connect*.",
            ],
          },
        ],
      },
      {
        title: "Send a message",
        says: [
          "Open PowerShell and run this, with your own topic in it:",
          { code: `Invoke-RestMethod -Method Post -Uri https://ntfy.sh/my-topic -Body "Backup is done"` },
          "It’s on the island right away. With curl, such as on a server, it’s this:",
          { code: `curl -d "Backup is done" ntfy.sh/my-topic` },
        ],
      },
      {
        title: "If nothing comes",
        says: [
          {
            list: [
              "**Look at the name.** It has to be the same in both places, letter by letter.",
              "**Look at the priority.** Messages with a low one stay off the island.",
              "**Look at the topic.** Open [ntfy.sh/app](https://ntfy.sh/app) and subscribe to it there. If nothing comes up there either, the message wasn’t sent.",
            ],
          },
        ],
      },
      {
        title: "Disconnect it",
        says: ["In the settings of the island, go to *Apps*, pick *ntfy* and click *Disconnect*. That deletes the address from your PC."],
      },
    ],
  },
};
