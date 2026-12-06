import { mount, Text, View } from "nsh";

function App() {
  return (
    <View style={{ flex: 1, alignItems: "center", justifyContent: "center" }}>
      <Text>Hello, World!</Text>
    </View>
  );
}

mount(App);
