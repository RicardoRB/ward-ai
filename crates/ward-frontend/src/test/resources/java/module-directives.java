@Deprecated
open module app.core {
  requires transitive static java.sql;
  requires app.util;
  exports app.api to app.client, app.other;
  opens app.model;
  uses app.spi.Service;
  provides app.spi.Service with app.impl.One, app.impl.Two;
}
