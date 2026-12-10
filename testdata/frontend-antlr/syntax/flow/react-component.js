/**
 * @flow
 */
import * as React from 'react';

type Props = {| +title: string, onClick?: () => void |};

function Button({ title, onClick }: Props): React.Node {
  const [open, setOpen]: [boolean, (boolean) => void] = React.useState<boolean>(false);
  const ref = React.useRef<?HTMLElement>(null);
  return (
    <div className="a:b" onClick={(event: SyntheticEvent<>): void => onClick && onClick()}>
      {title}: {open ? 'yes' : 'no'}
      <span data-x={(ref: any)}>it's: fine</span>
    </div>
  );
}

component Label(title: string, 'data-id' as id: string, ...rest: Props) renders Button {
  return <Button title={title} />;
}

export default (Button: React.AbstractComponent<Props>);
