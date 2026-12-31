/** The stylesheets, imported for their effect alone. */
declare module "*.css";

/** A drawing of the brand: the address of its file. */
declare module "*.svg" {
  const address: string;
  export default address;
}
